//! 灯光归一化、场景包围盒与主光合并回归。

use super::*;
use crate::canvas_scene::{CanvasSceneLight, CanvasSceneSnapshot};

#[test]
fn directional_headlight_and_shadow_follow_camera_orientation() {
    let mut light = CanvasSceneLight::new("headlight", CanvasLightKind::Directional);
    light.direction = [0.0, 0.0, -1.0];
    light.headlight = true;
    let lighting = SceneLighting::from_snapshot(
        &CanvasSceneSnapshot {
            lights: vec![light],
            ..Default::default()
        },
        None,
    );
    let mut camera = crate::canvas_wgpu::camera::OrbitCamera::default();
    camera.standard_view(crate::canvas_scene::CanvasStandardView::Front);
    let (front, front_shadow) = lighting.resolved_directional(camera);
    camera.standard_view(crate::canvas_scene::CanvasStandardView::Back);
    let (back, back_shadow) = lighting.resolved_directional(camera);
    assert!(front[2] < -0.999 && back[2] > 0.999);
    assert_ne!(front_shadow, back_shadow);
}

#[test]
fn finite_extreme_direction_keeps_a_unit_vector_in_uniform_fallback() {
    let direction = normalize([f32::MAX, 0.0, -f32::MAX]);
    assert!(direction.iter().all(|v| v.is_finite()));
    let squared = direction.iter().map(|v| v * v).sum::<f32>();
    assert!((squared - 1.0).abs() < 1.0e-6);
    assert!(direction[0] > 0.7 && direction[2] < -0.7);
}

#[test]
fn snapshot_limits_local_lights_and_preserves_spot_kind() {
    let mut lights = (0..6)
        .map(|index| CanvasSceneLight::new(index.to_string(), CanvasLightKind::Point))
        .collect::<Vec<_>>();
    lights[0].kind = CanvasLightKind::Spot;
    let params = SceneLighting::from_snapshot(
        &CanvasSceneSnapshot {
            lights,
            ..Default::default()
        },
        None,
    );

    assert_eq!(params.local_count, 4);
    assert_eq!(params.local_radiance_kind[0][3], 2.0);
}

#[test]
fn shadow_coverage_contains_large_offset_bounds_without_eighty_unit_clip() {
    let bounds = super::super::bounds::SceneAabb {
        minimum: [9_000.0, -500.0, -200.0],
        maximum: [11_000.0, 800.0, 900.0],
        occlusion_padding: None,
    };
    let matrix = shadow_matrix(Some(bounds), [0.45, -1.0, -0.35]);
    for point in bounds.corners() {
        let clip = matrix * rcmg_game::Vec4::new(point[0], point[1], point[2], 1.0);
        assert!(clip.x.abs() <= clip.w && clip.y.abs() <= clip.w);
        assert!(clip.z >= 0.0 && clip.z <= clip.w);
    }
}

#[test]
fn default_directional_shadow_covers_offset_scene_without_an_explicit_light() {
    let bounds = super::super::bounds::SceneAabb {
        minimum: [99.0, -2.0, 4.0],
        maximum: [101.0, 2.0, 6.0],
        occlusion_padding: None,
    };
    let lighting = SceneLighting::from_snapshot(&CanvasSceneSnapshot::default(), Some(bounds));
    for point in bounds.corners() {
        let clip =
            lighting.light_view_projection * rcmg_game::Vec4::new(point[0], point[1], point[2], 1.0);
        assert!(clip.x.abs() <= clip.w && clip.y.abs() <= clip.w);
        assert!(clip.z >= 0.0 && clip.z <= clip.w);
    }
}
