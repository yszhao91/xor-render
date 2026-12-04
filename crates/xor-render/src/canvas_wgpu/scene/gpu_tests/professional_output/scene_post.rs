//! 真Scene/原tracked capture专项；无第二Renderer、裸queue或替换附件。
use super::*;
use crate::canvas_wgpu::{CanvasCaptureError, WgpuCanvasAttachments};
use crate::production::{RenderAssetSnapshot, RenderMaterialAsset, RenderWorkStats};
use serde_json::{json, Value};
use std::{path::PathBuf, time::Duration};
mod admission;
mod capture;
mod fixture;
mod lifetime;
mod oracle;
mod project;
mod temporal;
mod views;
#[test]
#[ignore = "实际GPU：两语言1x/4x Scene depth/Post/HDR、CAD直通和None零新增"]
fn scene_post_real_views_depth_cad_and_disabled_have_exact_outputs() {
    let context = super::super::shared_surface::fixture::context(false);
    for python in [false, true] {
        let p = project::Project::new(python);
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            views::run(&context, &p, samples);
        }
    }
}
#[test]
#[ignore = "实际GPU：同Scene TAA历史pre-post、Bloom/Tone及HDR Capture同帧一致"]
fn scene_post_temporal_history_and_bloom_tone_capture_share_actual_source() {
    let context = super::super::shared_surface::fixture::context(false);
    for python in [false, true] {
        temporal::run(&context, &project::Project::new(python));
    }
}
#[test]
#[ignore = "实际GPU：原128同counter、Post候选exact/少1、旧编码与取消最后读者"]
fn scene_post_joint_capacity_and_encoded_readers_keep_original_leases() {
    let context = super::super::shared_surface::fixture::context(false);
    for python in [false, true] {
        let p = project::Project::new(python);
        admission::run(&context, &p);
        lifetime::run(&context, &p);
    }
}

mod switching;
#[test]
#[ignore = "实际GPU：不同真实PostA/B的未提交旧帧隔离、移除及逐个取消最后PSO/target读者"]
fn scene_post_different_programs_keep_encoded_images_and_release_after_last_cancel() {
    let context = super::super::shared_surface::fixture::context(false);
    for python in [false, true] {
        switching::run(&context, &project::Project::new(python));
    }
}
