//! 原始行不丢失败/缺失；GPU跨度、CPU间隔及实际完成事实分别存储。
use crate::canvas_wgpu::scene::gpu_timing::GpuRawQueryObservation;
use crate::production::{GpuFrameTiming, GpuTimingCoverage};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(super) enum Variant {
    OneSubmission,
    TwoSubmissions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(super) enum Pacing {
    BackToBack,
    Paced,
}

#[derive(Clone, Debug, serde::Serialize)]
pub(super) struct Artifact {
    pub label: String,
    pub extension: String,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(serde::Serialize)]
pub(super) struct Submission {
    pub ordinal: usize,
    pub range: [usize; 2],
    pub recipe_count: u32,
    pub pipeline_bind_calls: u32,
    pub evaluations: u64,
    pub actual_upload_bytes: u64,
    pub actual_copy_commands: u32,
    pub actual_replayed_bytes: u64,
    pub retained_frame_resources: usize,
    pub encode_started_ns: u128,
    pub encode_cpu_ns: u128,
    pub finish_cpu_ns: u128,
    pub submit_started_ns: u128,
    pub submit_finished_ns: u128,
    pub submission_index: String,
    pub callback_elapsed_ns: Option<u64>,
    pub poll_started_ns: Option<u128>,
    pub poll_finished_ns: Option<u128>,
    pub poll_wait_ok: Option<bool>,
    pub collect_cpu_ns: Option<u128>,
    pub gpu_samples: Vec<GpuFrameTiming>,
    pub raw_queries: Vec<GpuRawQueryObservation>,
    pub raw_query_capture_cpu_ns: u128,
    pub raw_attachments: Vec<RawQueryAttachment>,
    pub coverage: GpuTimingCoverage,
}

#[derive(serde::Serialize)]
pub(super) struct RawQueryAttachment {
    pub ticks: Artifact,
    pub mapping: Artifact,
}

#[derive(serde::Serialize)]
pub(super) struct GpuTotals {
    pub cook_sum_ms: Option<f64>,
    pub stage_dfg_sum_ms: Option<f64>,
    pub command_sum_ms: Option<f64>,
    pub command_union_ms: Option<f64>,
    pub gpu_gap_ms: Option<f64>,
}

#[derive(serde::Serialize)]
pub(super) struct Sample {
    pub label: String,
    pub block: usize,
    pub slot: usize,
    pub formal: bool,
    pub variant: Variant,
    pub pacing: Pacing,
    pub environment_stage_timing: bool,
    pub timeline_domain: u64,
    pub submissions: Vec<Submission>,
    pub polls_between_submissions: usize,
    pub polls_between_basis: Vec<String>,
    pub cpu_submit_gap_ns: Option<u128>,
    pub cpu_first_submit_through_wait_and_collect_ns: u128,
    pub gpu_totals: GpuTotals,
    pub output: Option<Artifact>,
    pub readback: Option<Readback>,
    pub failures: Vec<String>,
}

#[derive(serde::Serialize)]
pub(super) struct Readback {
    pub submission_index: String,
    pub callback_completed: bool,
    pub map_results: Vec<bool>,
    pub buffer_count: usize,
    pub buffer_bytes: u64,
    pub cpu_ns: u128,
}
