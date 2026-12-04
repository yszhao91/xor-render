//! 交互资格来自当前权威快照；CAD纯拾取代理不要求renderable。
use crate::canvas_scene::{CanvasLayerMask, CanvasSceneObject, CanvasSceneSnapshot};

pub(in crate::canvas_wgpu) fn eligible(
    scene: &CanvasSceneSnapshot,
    object: &CanvasSceneObject,
    view_mask: Option<CanvasLayerMask>,
) -> bool {
    object.selectable && geometry_eligible(scene, object, view_mask)
}

pub(in crate::canvas_wgpu) fn visible_surface_eligible(
    scene: &CanvasSceneSnapshot,
    object: &CanvasSceneObject,
    view_mask: Option<CanvasLayerMask>,
) -> bool {
    object.interaction_role.is_surface()
        && object.renderable
        && visible_in_view(scene, object, view_mask)
}

fn visible_in_view(
    scene: &CanvasSceneSnapshot,
    object: &CanvasSceneObject,
    view_mask: Option<CanvasLayerMask>,
) -> bool {
    let mask = view_mask.unwrap_or_else(|| {
        scene
            .camera
            .map_or(CanvasLayerMask::ALL, |camera| camera.cull_mask)
    });
    object.visible && object.layers.intersects(mask)
}

pub(in crate::canvas_wgpu) fn target_eligible(
    scene: &CanvasSceneSnapshot,
    id: &str,
    mask: Option<CanvasLayerMask>,
) -> bool {
    scene
        .objects
        .iter()
        .any(|object| object.id == id && eligible(scene, object, mask))
}

/// 仅证明当前view可见且角色允许原生几何判别；不授予选择或编辑资格。
fn geometry_eligible(
    scene: &CanvasSceneSnapshot,
    object: &CanvasSceneObject,
    view_mask: Option<CanvasLayerMask>,
) -> bool {
    object.interaction_role.allows_picking() && visible_in_view(scene, object, view_mask)
}

pub(in crate::canvas_wgpu) fn target_geometry_eligible(
    scene: &CanvasSceneSnapshot,
    id: &str,
    mask: Option<CanvasLayerMask>,
) -> bool {
    scene
        .objects
        .iter()
        .any(|object| object.id == id && geometry_eligible(scene, object, mask))
}

#[cfg(test)]
mod tests;
