//! QuerySet独立而timeline由真实timer派生；每提交callback仅由实际完成触发。
use super::{model::Submission, DfgSubmissionSentinel, FrameUploadPool, GpuFrameTimer};
use crate::production::{GpuTimingCoverage, ProductionPass};
use std::{
    ops::Range,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use web_time::{Duration, Instant};

pub(super) struct Encoded {
    command: Option<wgpu::CommandBuffer>,
    timer: GpuFrameTimer,
    completion: Arc<AtomicU64>,
    pub record: Submission,
}

pub(super) fn encode(
    fixture: &DfgSubmissionSentinel,
    pool: &mut FrameUploadPool,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    range: Range<usize>,
    mut timer: GpuFrameTimer,
    origin: Instant,
) -> Encoded {
    let encode_started_ns = origin.elapsed().as_nanos();
    let started = Instant::now();
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(device).expect("无实际Copy的诊断帧必须可准入");
    let ordinal = range.start;
    timer.begin_frame(
        device,
        queue,
        &mut encoder,
        ordinal as u64,
        &[ProductionPass::EnvironmentCook],
    );
    timer.begin_pass(&mut encoder, 0);
    let execution = fixture.encode(&mut encoder, &mut uploads, range.clone(), Some(&mut timer));
    timer.end_pass(&mut encoder, 0);
    timer.end_frame(&mut encoder);
    let actual_upload_bytes = uploads.bytes;
    let actual_copy_commands = uploads.copy_commands;
    let actual_replayed_bytes = uploads.replayed_bytes;
    let retained_frame_resources = uploads.test_retained_resource_count();
    uploads.finish(&mut encoder);
    let completion = Arc::new(AtomicU64::new(0));
    let completed = completion.clone();
    encoder.on_submitted_work_done(move || {
        let elapsed = u64::try_from(origin.elapsed().as_nanos())
            .unwrap_or(u64::MAX)
            .max(1);
        completed.store(elapsed, Ordering::Release);
    });
    let encode_cpu_ns = started.elapsed().as_nanos();
    let started = Instant::now();
    let command = encoder.finish();
    let finish_cpu_ns = started.elapsed().as_nanos();
    Encoded {
        command: Some(command),
        timer,
        completion,
        record: Submission {
            ordinal,
            range: [range.start, range.end],
            recipe_count: execution.recipe_count,
            pipeline_bind_calls: execution.pipeline_bind_calls,
            evaluations: execution.evaluation_count,
            encode_started_ns,
            encode_cpu_ns,
            finish_cpu_ns,
            actual_upload_bytes,
            actual_copy_commands,
            actual_replayed_bytes,
            retained_frame_resources,
            submit_started_ns: 0,
            submit_finished_ns: 0,
            submission_index: String::new(),
            callback_elapsed_ns: None,
            poll_started_ns: None,
            poll_finished_ns: None,
            poll_wait_ok: None,
            collect_cpu_ns: None,
            gpu_samples: Vec::new(),
            raw_queries: Vec::new(),
            raw_query_capture_cpu_ns: 0,
            raw_attachments: Vec::new(),
            coverage: GpuTimingCoverage::default(),
        },
    }
}

impl Encoded {
    pub(super) fn submit(&mut self, queue: &wgpu::Queue, origin: Instant) {
        self.record.submit_started_ns = origin.elapsed().as_nanos();
        let index = queue.submit([self.command.take().expect("每encoder只submit一次")]);
        self.record.submit_finished_ns = origin.elapsed().as_nanos();
        self.record.submission_index = format!("{index:?}");
    }

    pub(super) fn wait(&mut self, device: &wgpu::Device, origin: Instant) {
        self.record.poll_started_ns = Some(origin.elapsed().as_nanos());
        self.record.poll_wait_ok = Some(
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(Duration::from_secs(30)),
                })
                .is_ok(),
        );
        self.record.poll_finished_ns = Some(origin.elapsed().as_nanos());
        self.collect(device);
    }

    pub(super) fn collect(&mut self, device: &wgpu::Device) {
        let capture_started = Instant::now();
        self.record
            .raw_queries
            .extend(self.timer.test_ready_raw_query_slots());
        self.record.raw_query_capture_cpu_ns += capture_started.elapsed().as_nanos();
        let started = Instant::now();
        // collect包含原非阻塞Poll；Paced的实际提交间隔单列全部调用，不隐藏。
        self.timer.collect_ready_results(device);
        self.record.collect_cpu_ns = Some(started.elapsed().as_nanos());
        self.record.gpu_samples.extend(self.timer.take_samples());
        self.record.coverage = self.timer.coverage();
        self.record.callback_elapsed_ns = match self.completion.load(Ordering::Acquire) {
            0 => None,
            elapsed => Some(elapsed),
        };
    }
}
