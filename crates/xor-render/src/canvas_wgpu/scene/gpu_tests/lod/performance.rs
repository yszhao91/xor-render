//! 同一生产Canvas、共享源、固定ABBA；测量候选不改变LOD质量或生产默认。
use super::super::target_budget::support as target;
use super::super::{image, visibility};
use super::*;
use crate::production::{
    GpuFrameTiming, GpuTimingCoverage, ProductionFrameDiagnostics, ProductionPass,
};
use web_time::Instant;

mod contracts;
mod fixture;
mod frame;
mod geometry;
mod measurement;
mod model;
mod quality;
mod report;
mod statistics;

#[test]
#[ignore = "真实GPU Release：LOD开关、小/高细分共享网格四场景各16ABBA，完整冷/稳态与质量原件"]
fn public_lod_abba_records_real_canvas_geometry_cpu_and_gpu_costs() {
    report::run();
}
