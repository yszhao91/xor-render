//! 零原点世界发布仍有严格相机语义；预算更新不能伪造坐标域退休。
use super::*;
use crate::{
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::camera::OrbitCamera,
};

fn source() -> CanvasWorldSceneSnapshot {
    CanvasWorldSceneSnapshot {
        camera: Some(CanvasSceneCamera {
            cull_mask: CanvasLayerMask::ALL,
            position: [0.0, 0.0, 1.0],
            target: Some([0.0; 3]),
            rotation_degrees: [0.0; 3],
            up: Some([0.0, 1.0, 0.0]),
            projection: CanvasProjection::Perspective {
                vertical_fov_degrees: 5.0,
                near: 0.0001,
                far: 10.0,
            },
        }),
        ..Default::default()
    }
}

#[test]
fn world_scene_publication_zero_origin_replaces_legacy_clamps_then_allows_active_noop() {
    let source = source();
    let frame = CanvasWorldFrame::default();
    let local = frame.localize(&source).unwrap();
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(local.camera.unwrap());
    assert_ne!(
        camera.scene_camera().projection,
        local.camera.unwrap().projection
    );
    // 完全相同快照+Default框架仍须接受第一次世界入口；不虚构原点变更。
    let prepared = prepare_world_scene(&source, frame, frame, &local, false)
        .unwrap()
        .unwrap();
    assert!(!prepared.rebased);
    camera.apply_validated_view_camera(prepared.camera.unwrap());
    assert_eq!(
        camera.scene_camera().projection,
        local.camera.unwrap().projection
    );
    let expected = ViewCamera::from_scene(local.camera.unwrap(), [16, 256]).unwrap();
    assert_eq!(
        ViewCamera::from_orbit(&camera, [16, 256])
            .unwrap()
            .view_projection(),
        expected.view_projection()
    );
    assert!(prepare_world_scene(&source, frame, frame, &local, true)
        .unwrap()
        .is_none());
    // 局部入口恢复自己的兼容合同，下一次world再进入不能被same snapshot吞掉。
    camera.apply_scene_camera(local.camera.unwrap());
    assert_ne!(
        camera.scene_camera().projection,
        local.camera.unwrap().projection
    );
    assert!(prepare_world_scene(&source, frame, frame, &local, false)
        .unwrap()
        .unwrap()
        .camera
        .is_some());
}

#[test]
fn world_scene_publication_same_origin_budget_change_publishes_without_rebase_or_camera_reset() {
    let source = source();
    let frame = CanvasWorldFrame::default();
    let local = frame.localize(&source).unwrap();
    let changed_budget = CanvasWorldFrame::new([0.0; 3], 0.002).unwrap();
    let prepared = prepare_world_scene(&source, changed_budget, frame, &local, true)
        .unwrap()
        .unwrap();
    assert!(!prepared.rebased);
    assert!(prepared.camera.is_none());
    assert_eq!(prepared.scene, local);
    assert!(
        prepare_world_scene(&source, changed_budget, changed_budget, &local, true)
            .unwrap()
            .is_none()
    );
    let moved = CanvasWorldFrame::new([1.0, 0.0, 0.0], 0.002).unwrap();
    let prepared = prepare_world_scene(&source, moved, changed_budget, &local, true)
        .unwrap()
        .unwrap();
    assert!(prepared.rebased);
    assert!(prepared.camera.is_some());
}
