//! 两个真实提交封套GPU综合合同；默认不执行，不以CPU历史代替真实运动附件。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{
        CanvasGizmoMode, CanvasInstanceDelta, CanvasInstanceUpdate, CanvasProjection,
        CanvasSceneCamera,
    },
    canvas_wgpu::{
        CanvasSurfaceOutputMetadata, WgpuCanvasAttachments, WgpuCanvasOutputConsumer,
        WgpuCanvasSurfaceOutput,
    },
    production::{RenderAssetSnapshot, SceneMsaaMode},
};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod capture;
mod fixture;
mod lifecycle;
mod oracle;
mod owners;
mod protocol;
mod temporal_aa;
mod values;

const EXTENT: [u32; 2] = [64, 32];
const OUTPUTS: CanvasAuxiliaryOutputs = CanvasAuxiliaryOutputs {
    depth: true,
    normal_roughness: true,
    object_id: true,
    motion_vectors: true,
};

fn json(label: &str, value: serde_json::Value) {
    super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
