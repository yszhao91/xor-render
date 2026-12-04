//! 拒绝对照的GPU/CPU版本快照；克隆实际Buffer时同时持有匹配收费凭证。
use super::*;
use crate::canvas_wgpu::scene::{bounds::SceneAabb, visibility::VisibilityTestBuffers};

pub(super) fn versions(renderer: &WgpuCanvasRenderer) -> (VisibilityTestBuffers, u64) {
    let scene = renderer
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .scene
        .as_ref()
        .unwrap();
    (scene.test_admission_buffers(), scene.capacity_bytes)
}

pub(super) fn bounds(renderer: &WgpuCanvasRenderer) -> Vec<(String, Option<SceneAabb>)> {
    renderer
        .scene
        .bounds
        .world_records()
        .map(|(_, id, bound)| (id.to_owned(), bound))
        .collect()
}
