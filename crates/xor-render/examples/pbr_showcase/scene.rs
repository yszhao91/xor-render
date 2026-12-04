//! 展示场景只包含真实模型、中性接影地面和明确记录的辅助方向灯。
use super::assets::PreparedModel;
use xor_render::canvas_scene::{
    CanvasLayerMask, CanvasLightKind, CanvasProjection, CanvasSceneCamera, CanvasSceneLight,
    CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};

pub(super) fn prepare(model: &PreparedModel) -> CanvasSceneSnapshot {
    let mut floor = CanvasSceneObject::new("showcase-floor", CanvasSceneShape::Plane);
    floor.position = [0.0, model.ground_y, 0.0];
    floor.scale = [10.0, 1.0, 10.0];
    floor.material.inline_surface.base_color = [0.07, 0.07, 0.07, 1.0];
    floor.material.inline_surface.metallic = 0.0;
    floor.material.inline_surface.roughness = 0.85;
    let mut key = CanvasSceneLight::new("showcase-key", CanvasLightKind::Directional);
    key.direction = [-0.45, -0.75, -0.48];
    key.color = [1.0, 0.97, 0.93];
    key.intensity = 1500.0;
    CanvasSceneSnapshot {
        objects: vec![model.object.clone(), floor],
        lights: vec![key],
        ..Default::default()
    }
}

pub(super) fn camera(yaw_degrees: f32, distance: f32) -> CanvasSceneCamera {
    let yaw = yaw_degrees.to_radians();
    CanvasSceneCamera {
        cull_mask: CanvasLayerMask::ALL,
        position: [yaw.sin() * distance, distance * 0.12, yaw.cos() * distance],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        rotation_degrees: [0.0; 3],
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 35.0,
            near: 0.05,
            far: 50.0,
        },
    }
}
