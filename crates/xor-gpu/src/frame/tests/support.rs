//! 原Factory实际设备与4B Copy观察；无第二Queue或外部拼装回执。
use crate::{
    GpuContext, GpuFrameCommands, GpuFrameParticipant, GpuFrameSubmission, GpuFrameSubmitError,
};
use std::{
    future::Future,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll, Wake, Waker},
    time::Duration,
};

struct ThreadWake(std::thread::Thread);
impl Wake for ThreadWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}
pub(super) fn block_on<T>(future: impl Future<Output = T>) -> T {
    let waker = Waker::from(Arc::new(ThreadWake(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}
pub(super) fn context() -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        backend_options: wgpu::BackendOptions::default(),
        display: None,
    });
    let context = block_on(GpuContext::request(
        instance,
        &wgpu::RequestAdapterOptions::default(),
        |_| wgpu::DeviceDescriptor::default(),
    ))
    .expect("共同封套合同需要真实GPU Context");
    eprintln!("共同帧GPU：{:?}", context.adapter().get_info());
    context
}
pub(super) fn buffer(context: &Arc<GpuContext>, value: u32, readback: bool) -> Arc<wgpu::Buffer> {
    let buffer = Arc::new(context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("共同帧独立4B原件"),
        size: 4,
        usage: if readback {
            wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST
        } else {
            wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST
        },
        mapped_at_creation: true,
    }));
    buffer
        .slice(..)
        .get_mapped_range_mut()
        .copy_from_slice(&value.to_le_bytes());
    buffer.unmap();
    buffer
}
pub(super) fn mapped_value(context: &Arc<GpuContext>, readback: &wgpu::Buffer) -> u32 {
    let (tx, rx) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            tx.send(result).unwrap();
        });
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let mapped = readback.slice(..).get_mapped_range();
    let value = u32::from_le_bytes(mapped.as_ref().try_into().unwrap());
    drop(mapped);
    readback.unmap();
    value
}
pub(super) fn actual_value(context: &Arc<GpuContext>, source: &wgpu::Buffer) -> u32 {
    let readback = buffer(context, 0, true);
    let mut frame = context.create_frame_encoder(Some("独立真实未提交检查"));
    frame.copy_buffer_to_buffer(source, 0, &readback, 0, 4);
    context.submit_frame(frame.finish()).unwrap();
    mapped_value(context, &readback)
}
#[derive(Default)]
pub(super) struct History {
    pub previous: Option<Arc<wgpu::Buffer>>,
    pub receipts: Vec<u64>,
}
pub(super) struct Candidate {
    pub history: Arc<Mutex<History>>,
    pub snapshot: Arc<wgpu::Buffer>,
    pub input: Arc<wgpu::Buffer>,
    pub prepares: Arc<AtomicUsize>,
    pub publications: Arc<AtomicUsize>,
    pub rejected: bool,
    pub dropped: Arc<AtomicUsize>,
}
impl GpuFrameParticipant for Candidate {
    fn prepare(
        &mut self,
        _: &Arc<GpuContext>,
        prelude: &mut wgpu::CommandEncoder,
    ) -> Result<(), GpuFrameSubmitError> {
        self.prepares.fetch_add(1, Ordering::SeqCst);
        if self.rejected {
            return Err(GpuFrameSubmitError::Preparation("第二参与者拒绝".into()));
        }
        if let Some(previous) = &self.history.lock().unwrap().previous {
            prelude.copy_buffer_to_buffer(previous, 0, &self.input, 0, 4);
        } else {
            prelude.clear_buffer(&self.input, 0, None);
        }
        Ok(())
    }
    fn submitted(self: Box<Self>, receipt: &GpuFrameSubmission) {
        let mut history = self.history.lock().unwrap();
        history.previous = Some(Arc::clone(&self.snapshot));
        history.receipts.push(receipt.sequence());
        self.publications.fetch_add(1, Ordering::SeqCst);
    }
}
impl Drop for Candidate {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}
pub(super) struct Encoded {
    pub commands: GpuFrameCommands,
    pub readback: Arc<wgpu::Buffer>,
    pub candidate: std::sync::Weak<wgpu::Buffer>,
}
pub(super) fn encode(
    context: &Arc<GpuContext>,
    history: &Arc<Mutex<History>>,
    value: u32,
) -> Encoded {
    let source = buffer(context, value, false);
    let snapshot = buffer(context, 0, false);
    let input = buffer(context, 0, false);
    let readback = buffer(context, 0, true);
    let candidate = Arc::downgrade(&snapshot);
    let mut frame = context.create_frame_encoder(Some("先编码后确定previous"));
    let slot = frame.claim_participant(history).unwrap();
    frame.copy_buffer_to_buffer(&input, 0, &readback, 0, 4);
    frame.copy_buffer_to_buffer(&source, 0, &snapshot, 0, 4);
    slot.install(Box::new(Candidate {
        history: Arc::clone(history),
        snapshot,
        input,
        prepares: Arc::default(),
        publications: Arc::default(),
        rejected: false,
        dropped: Arc::default(),
    }));
    Encoded {
        commands: frame.finish(),
        readback,
        candidate,
    }
}
