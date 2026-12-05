//! 首层实际GPU综合；默认不执行，不拿CPU simulate或预算差值代替真实粒子。
use super::*;
use crate::{
    canvas_scene::{
        CanvasGizmoMode, CanvasLayerMask, CanvasParticleEmitter, CanvasParticleParameters,
        CanvasProjection, CanvasSceneCamera, EnvironmentMode,
    },
    canvas_wgpu::{CanvasRenderError, WgpuCanvasAttachments},
    production::{SceneMsaaMode, TemporalAaMode},
};
use std::sync::Arc;
mod fixture;
mod fog;
mod io;
mod lifecycle;
mod precipitation;
const EXTENT: [u32; 2] = [64, 64];
#[test]
#[ignore = "必须真实Device执行GPU粒子及共同提交；Root统一执行"]
fn e98_particles_actual_compaction_hdr_reactive_submission_cancellation_and_budget_lifetimes() {
    let context = super::shared_surface::fixture::context(false);
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        lifecycle::run(&context, samples);
    }
}
