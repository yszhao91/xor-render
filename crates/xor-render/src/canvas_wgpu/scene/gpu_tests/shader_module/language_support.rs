//! 作者语言GPU夹具共用设备、参与者与完成读回；没有生产调度器或额外资源银行。
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::Duration;
use xor_gpu::{
    GpuContext, GpuFrameEncoder, GpuFrameParticipant, GpuFrameSubmission, GpuFrameSubmitError,
    GpuInstance,
};

pub(in crate::canvas_wgpu::scene::gpu_tests) fn context() -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("dx12") => wgpu::Backends::DX12,
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Err(_) => wgpu::Backends::PRIMARY,
        Ok(other) => panic!("未知实际GPU后端：{other}"),
    };
    let instance = GpuInstance::new(wgpu::InstanceDescriptor {
        backends: backend,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let context = pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions::default(),
        |_| wgpu::DeviceDescriptor::default(),
    ))
    .expect("原共享设备工厂必须成功，不静默跳过");
    let actual = context.adapter().get_info();
    assert!(backend.contains(match actual.backend {
        wgpu::Backend::Dx12 => wgpu::Backends::DX12,
        wgpu::Backend::Vulkan => wgpu::Backends::VULKAN,
        _ => panic!("本GPU门仅准DX12/Vulkan：{actual:?}"),
    }));
    assert!(context
        .downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS));
    let limits = context.device().limits();
    assert!(limits.max_compute_workgroup_size_x >= 8);
    assert!(limits.max_compute_invocations_per_workgroup >= 8);
    assert!(limits.max_compute_workgroup_storage_size >= 32);
    eprintln!(
        "Module actual GPU: {actual:?}; requested_features={:?}; limits={limits:?}",
        context.device().features()
    );
    context
}

pub(in crate::canvas_wgpu::scene::gpu_tests) trait FrameHold:
    Send + Sync
{
    fn context(&self) -> &Arc<GpuContext>;
    fn submitted(&self) -> &AtomicU64;
}
struct Participant<T: FrameHold>(Arc<T>);
pub(in crate::canvas_wgpu::scene::gpu_tests) fn register<T: FrameHold + 'static>(
    owner: &Arc<T>,
    frame: &mut GpuFrameEncoder,
) {
    assert!(Arc::ptr_eq(frame.context(), owner.context()));
    let slot = frame.claim_participant(owner).unwrap();
    slot.install(Box::new(Participant(Arc::clone(owner))));
}
impl<T: FrameHold + 'static> GpuFrameParticipant for Participant<T> {
    fn prepare(
        &mut self,
        context: &Arc<GpuContext>,
        _: &mut wgpu::CommandEncoder,
    ) -> Result<(), GpuFrameSubmitError> {
        if !Arc::ptr_eq(context, self.0.context()) {
            return Err(GpuFrameSubmitError::ContextMismatch);
        }
        if self.0.submitted().load(Ordering::Acquire) != 0 {
            return Err(GpuFrameSubmitError::Preparation(
                "fixture不能重复提交同一输出".into(),
            ));
        }
        Ok(())
    }
    fn submitted(self: Box<Self>, receipt: &GpuFrameSubmission) {
        self.0
            .submitted()
            .store(receipt.sequence(), Ordering::Release);
        let keep = self.0;
        receipt
            .context()
            .queue()
            .on_submitted_work_done(move || drop(keep));
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn read_buffer(
    context: &GpuContext,
    buffer: &wgpu::Buffer,
    receipt: &GpuFrameSubmission,
) -> Vec<u8> {
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        send.send(result).unwrap();
    });
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: Some(receipt.submission_index().clone()),
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    receive
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .unwrap();
    let bytes = buffer.get_mapped_range(..).to_vec();
    buffer.unmap();
    bytes
}
