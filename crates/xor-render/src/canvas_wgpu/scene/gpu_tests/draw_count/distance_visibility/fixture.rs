//! 借既有真实Count上下文/分页/LOD资产；本轮只改变作者距离和视图，不复制GPU算法。
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasLightKind, CanvasProjection, CanvasSceneLight};

pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::data::scene();
    scene.camera.as_mut().unwrap().projection = CanvasProjection::Orthographic {
        vertical_size: 4.0,
        near: 0.1,
        far: 200.0,
    };
    for (index, object) in scene.objects.iter_mut().enumerate() {
        object.position[2] = match index % 3 {
            0 => 3.0,
            1 => 1.5,
            _ => 0.0,
        };
        if index % 3 == 1 {
            object.position[0] = 0.0;
            object.position[1] = 0.0;
        }
        object.material.inline_surface.unlit = true;
        if !object.visible && object.cast_shadows {
            // 大场景Shadow fit仍须让真实隐藏caster覆盖实际像素，避免全clear的弱夹具。
            object.scale = [4.0; 3];
            object.position = [0.0; 3];
        }
    }
    scene.objects[0].selected = true;
    let mut large = CanvasSceneObject::new("distance-large-near-end", CanvasSceneShape::Cube);
    large.position = [0.0, 0.0, -30.0];
    large.scale = [0.1, 0.1, 70.0];
    large.cast_shadows = false;
    large.material.inline_surface.unlit = true;
    scene.objects.push(large);
    let mut light = CanvasSceneLight::new("distance-sun", CanvasLightKind::Directional);
    light.direction = [-0.4, -0.6, -1.0];
    scene.lights.push(light);
    (scene, assets)
}

pub(super) fn views(
    scene: &CanvasSceneSnapshot,
    distances: [Option<f32>; 2],
) -> Vec<RenderCanvasRequest> {
    let mut views = super::super::data::views(scene, [3, 3]);
    for (slot, request) in views[..2].iter_mut().enumerate() {
        let view = request.view_camera.as_mut().unwrap();
        view.visibility_distance = distances[slot].map_or(
            CanvasVisibilityDistance::Disabled,
            CanvasVisibilityDistance::MaxDistance,
        );
        if slot == 1 {
            view.camera.position[2] = 8.0;
        }
    }
    views
}

pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    lod: bool,
    spatial: bool,
    fixed: bool,
) -> WgpuCanvasRenderer {
    let mut config = f::config(lod, spatial);
    config.shadow_quality = ShadowQuality::Low;
    let mut renderer = f::renderer(context, scene, assets, config, fixed);
    renderer.set_gizmo_mode(CanvasGizmoMode::Move);
    renderer
}

/// 独立f64最近点参考；由真正GPU世界bounds原件计算，不重写被测归一化Shader数学。
pub(super) fn inside_distance(bound: &[u32], eye: [f32; 3], distance: Option<f32>) -> bool {
    let Some(distance) = distance else {
        return true;
    };
    if f32::from_bits(bound[3]) == 0.0 {
        return true;
    }
    let center: [f64; 3] = std::array::from_fn(|axis| f64::from(f32::from_bits(bound[axis])));
    let extent: [f64; 3] = std::array::from_fn(|axis| f64::from(f32::from_bits(bound[axis + 4])));
    if center.iter().chain(&extent).any(|x| !x.is_finite()) || extent.iter().any(|x| *x < 0.0) {
        return true;
    }
    let mut squared = 0.0;
    for axis in 0..3 {
        let point =
            f64::from(eye[axis]).clamp(center[axis] - extent[axis], center[axis] + extent[axis]);
        squared += (point - f64::from(eye[axis])).powi(2);
    }
    let l1 = |v: [f64; 3]| v.into_iter().map(f64::abs).sum::<f64>();
    let epsilon =
        0.00001 * (l1(center) + l1(extent) + l1(eye.map(f64::from)) + f64::from(distance) + 1.0);
    squared.sqrt() <= f64::from(distance) + epsilon
}
