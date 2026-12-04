//! 四组固定操作；Paced必须首提交真正完成后才装配第二个encoder。
use super::{
    model::{Pacing, Sample, Variant},
    *,
};
use web_time::Instant;

pub(super) struct Inputs<'a> {
    pub fixture: &'a DfgSubmissionSentinel,
    pub pool: &'a mut FrameUploadPool,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub block: usize,
    pub slot: usize,
    pub variant: Variant,
    pub pacing: Pacing,
    pub stages: bool,
    pub label: String,
}

/// Actual bytes保存后返回；外层完成全部GPU操作后才运行一次原f64 oracle。
pub(super) fn record(input: Inputs<'_>) -> (Sample, Option<Vec<u8>>) {
    let origin = Instant::now();
    let mut first_timer = GpuFrameTimer::new(input.device);
    let timeline_domain = first_timer.timeline_domain();
    first_timer.test_set_environment_stage_timing(input.stages);
    let first_range = if input.variant == Variant::OneSubmission {
        0..2
    } else {
        0..1
    };
    let mut first = submission::encode(
        input.fixture,
        input.pool,
        input.device,
        input.queue,
        first_range,
        first_timer,
        origin,
    );
    let mut encoded = Vec::with_capacity(2);
    let mut failures = Vec::new();
    let mut polls_between_basis = Vec::new();
    match (input.variant, input.pacing) {
        (Variant::OneSubmission, _) => {
            first.submit(input.queue, origin);
            first.wait(input.device, origin);
            encoded.push(first);
        }
        (Variant::TwoSubmissions, Pacing::BackToBack) => {
            let mut timer = GpuFrameTimer::new_in_timeline(input.device, timeline_domain);
            timer.test_set_environment_stage_timing(input.stages);
            let mut second = submission::encode(
                input.fixture,
                input.pool,
                input.device,
                input.queue,
                1..2,
                timer,
                origin,
            );
            // 所有含内部Poll的编码准备都在第一次submit前；两submit之间没有Poll/Wait。
            first.submit(input.queue, origin);
            second.submit(input.queue, origin);
            second.wait(input.device, origin);
            first.collect(input.device);
            encoded.extend([first, second]);
        }
        (Variant::TwoSubmissions, Pacing::Paced) => {
            first.submit(input.queue, origin);
            first.wait(input.device, origin);
            if first.record.callback_elapsed_ns.is_none()
                || first.record.poll_wait_ok != Some(true)
                || first.record.gpu_samples.len() != 1
            {
                failures.push("Paced首批真实完成/query收集尚未闭合".into());
            }
            let mut timer = GpuFrameTimer::new_in_timeline(input.device, timeline_domain);
            timer.test_set_environment_stage_timing(input.stages);
            let mut second = submission::encode(
                input.fixture,
                input.pool,
                input.device,
                input.queue,
                1..2,
                timer,
                origin,
            );
            // 数量来自实际固定调用链；不把准备内部的非阻塞Poll隐藏成零间隔。
            polls_between_basis.extend(
                [
                    "首批显式Poll(Wait)",
                    "首批collect的Poll",
                    "第二批pool.begin前后两个Poll",
                    "第二批timer.begin_frame/collect的Poll",
                ]
                .map(String::from),
            );
            second.submit(input.queue, origin);
            second.wait(input.device, origin);
            encoded.extend([first, second]);
        }
    }
    let first_submit_ns = encoded[0].record.submit_started_ns;
    let cpu_first_submit_through_wait_and_collect_ns =
        origin.elapsed().as_nanos() - first_submit_ns;
    let cpu_submit_gap_ns = (encoded.len() == 2)
        .then(|| encoded[1].record.submit_started_ns - encoded[0].record.submit_finished_ns);
    let submissions = encoded.into_iter().map(|entry| entry.record).collect();
    let (bytes, readback, readback_errors) =
        capture::read(&input.fixture.output(), input.device, input.queue);
    failures.extend(readback_errors);
    // 完整实际图像及原始metadata落盘优先，任何数值/时间断言在外层之后。
    let output = bytes
        .as_ref()
        .map(|data| evidence::save(&format!("{}-lut", input.label), "rgba16f", data));
    let mut sample = Sample {
        label: input.label,
        block: input.block,
        slot: input.slot,
        formal: input.block >= 2,
        variant: input.variant,
        pacing: input.pacing,
        environment_stage_timing: input.stages,
        timeline_domain,
        submissions,
        polls_between_submissions: if polls_between_basis.is_empty() { 0 } else { 5 },
        polls_between_basis,
        cpu_submit_gap_ns,
        cpu_first_submit_through_wait_and_collect_ns,
        gpu_totals: statistics::missing(),
        output,
        readback: Some(readback),
        failures,
    };
    let (totals, timing_errors) = statistics::totals(&sample);
    sample.gpu_totals = totals;
    sample.failures.extend(timing_errors);
    (sample, bytes)
}
