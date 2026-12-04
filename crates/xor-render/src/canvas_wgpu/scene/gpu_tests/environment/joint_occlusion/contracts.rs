//! 图/工作事实与真实query分别验收，共用原current-frame身份。
use super::*;
use crate::production::{CompiledProductionGraph, EnvironmentBatchGraphPlan};
mod graph;
mod timing;

pub(super) fn verify(
    diagnostics: &ProductionFrameDiagnostics,
    graph: &CompiledProductionGraph,
    actual_batch: Option<&EnvironmentBatchGraphPlan>,
    samples: &[GpuFrameTiming],
    producer: bool,
) -> Vec<String> {
    let mut errors = graph::verify(diagnostics, graph, actual_batch, producer);
    errors.extend(timing::verify(diagnostics, actual_batch, samples, producer));
    errors
}

pub(super) fn uploads(
    diagnostics: &ProductionFrameDiagnostics,
    render: &[GpuFrameTiming],
    upload: &[GpuFrameTiming],
) -> Vec<String> {
    timing::uploads(diagnostics, render, upload)
}
