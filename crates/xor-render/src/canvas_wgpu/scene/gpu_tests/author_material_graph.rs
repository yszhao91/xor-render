//! 两个真实生产GPU综合：同作者参考表面，以及程序更新/旧编码/额度原子性。
use super::*;
use super::{shared_surface::fixture as base, temporal_motion::capture};
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{CanvasGizmoMode, EnvironmentMode},
    production::{RenderAssetSnapshot, SceneMsaaMode},
};
use std::sync::Arc;
use xor_asset::{
    MaterialGraph, MaterialGraphNode as Node, MaterialGraphOperation as Op, MaterialGraphOverride,
    MaterialGraphSurfaceOutput as Output, MaterialGraphValue as Value,
};
mod fixture;
mod fog;
mod lifecycle;
mod native;
mod sampling;
mod shelter;
mod terrain;
mod typed_python;
mod values;
mod xsl;

const OUTPUTS: CanvasAuxiliaryOutputs = CanvasAuxiliaryOutputs {
    depth: true,
    normal_roughness: true,
    object_id: true,
    motion_vectors: false,
};

fn fact(label: &str, value: serde_json::Value) {
    super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
