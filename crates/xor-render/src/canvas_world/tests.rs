//! 源精度和域一致性的数学合同；不将 CPU 转换当成真实 GPU 验收。
use super::*;
use crate::canvas_scene::*;

fn source() -> CanvasWorldSceneSnapshot {
    let mut object = CanvasSceneObject::new("exact", CanvasSceneShape::Cube);
    object.rotation_degrees = [10.0, 20.0, 30.0];
    object.scale = [0.5, 2.0, 3.0];
    object.pick_triangles = std::sync::Arc::new(vec![[[0.0; 3]; 3]]);
    let object = object.with_coordinates(
        [100_000.000_976_562_5, -100_000.0, 3.0],
        vec![[100_000.000_976_562_5, -100_000.0, 3.0]],
    );
    CanvasSceneSnapshot {
        objects: vec![object],
        lights: vec![CanvasSceneLight::new("point", CanvasLightKind::Point)
            .with_position([100_001.0, -99_998.0, 4.0])],
        camera: Some(CanvasSceneCamera {
            position: [100_000.0, -100_000.0, 6.0],
            target: Some([100_000.0, -100_000.0, 3.0]),
            up: Some([0.0, 1.0, 0.0]),
            rotation_degrees: [0.0; 3],
            cull_mask: CanvasLayerMask::ALL,
            projection: CanvasProjection::Orthographic {
                vertical_size: 2.0,
                near: 0.1,
                far: 10.0,
            },
        }),
        ..Default::default()
    }
}

#[test]
fn world_source_preserves_submillimeter_detail_before_f32_encoding() {
    let source = source();
    let frame = CanvasWorldFrame::new([100_000.0, -100_000.0, 0.0], 1e-6).unwrap();
    let local = frame.localize(&source).unwrap();
    assert_eq!(
        source.objects[0].position[0] as f32, 100_000.0_f32,
        "直接世界 f32 确实无法保留这项细节，不能用已舍入源构造假高精度"
    );
    assert_eq!(local.objects[0].position, [1.0 / 1024.0, 0.0, 3.0]);
    assert_eq!(local.objects[0].pick_path[0], local.objects[0].position);
    assert_eq!(
        local.objects[0].rotation_degrees,
        source.objects[0].rotation_degrees
    );
    assert_eq!(local.objects[0].scale, source.objects[0].scale);
    assert!(std::sync::Arc::ptr_eq(
        &local.objects[0].pick_triangles,
        &source.objects[0].pick_triangles
    ));
    assert_eq!(local.lights[0].position, [1.0, 2.0, 4.0]);
    assert_eq!(local.lights[0].direction, source.lights[0].direction);
    assert_eq!(local.camera.unwrap().position, [0.0, 0.0, 6.0]);
    assert_eq!(local.camera.unwrap().target, Some([0.0, 0.0, 3.0]));
    assert_eq!(
        frame.world_position(local.objects[0].position).unwrap(),
        source.objects[0].position
    );
}

#[test]
fn world_rebase_always_uses_immutable_author_source() {
    let source = source();
    let before = source.clone();
    let a = CanvasWorldFrame::new([100_000.0, -100_000.0, 0.0], 1e-6).unwrap();
    let b = CanvasWorldFrame::new([100_002.0, -99_996.0, 0.0], 1e-6).unwrap();
    let first = a.localize(&source).unwrap();
    let second = b.localize(&source).unwrap();
    assert_eq!(second.objects[0].position[0], -2.0 + 1.0 / 1024.0);
    assert_eq!(a.localize(&source).unwrap(), first);
    assert_eq!(source, before);
    let json = serde_json::to_string(&source).unwrap();
    assert_eq!(
        serde_json::from_str::<CanvasWorldSceneSnapshot>(&json).unwrap(),
        source
    );
}

#[test]
fn world_precision_budget_and_nonfinite_tail_are_explicit_errors() {
    assert_eq!(
        CanvasWorldFrame::new([f64::NAN, 0.0, 0.0], 1e-6),
        Err(CanvasWorldError::InvalidFrame)
    );
    assert!(CanvasWorldFrame::new([0.0; 3], 0.0).is_err());
    assert!(CanvasWorldFrame::new([1e16, 0.0, 0.0], 0.001).is_err());
    let frame = CanvasWorldFrame::new([0.0; 3], 1e-6).unwrap();
    assert!(matches!(
        frame.local_position([100_000.001, 0.0, 0.0]),
        Err(CanvasWorldError::PrecisionExceeded { axis: 0, .. })
    ));
    assert!(
        matches!(
            frame.local_position([100_000.0, 0.0, 0.0]),
            Err(CanvasWorldError::PrecisionExceeded { axis: 0, .. })
        ),
        "恰好可表示的点也不能掩盖局部区域分辨率不足"
    );
    assert_eq!(
        frame.local_position([f64::MAX, 0.0, 0.0]),
        Err(CanvasWorldError::NonFinitePosition)
    );
    assert!(matches!(
        frame.world_position([f32::MAX, 0.0, 0.0]),
        Err(CanvasWorldError::PrecisionExceeded { .. })
    ));
    let mut source = source();
    let good = CanvasWorldFrame::new([100_000.0, -100_000.0, 0.0], 1e-6).unwrap();
    source.lights[0].position[2] = f64::NAN;
    assert_eq!(
        good.localize(&source),
        Err(CanvasWorldError::NonFinitePosition)
    );
    source.lights.clear();
    source.objects[0].pick_path.push([0.0, f64::INFINITY, 0.0]);
    assert_eq!(
        good.localize(&source),
        Err(CanvasWorldError::NonFinitePosition)
    );
}

#[test]
fn world_view_batch_rejects_tail_camera_and_preserves_cuts_and_requests() {
    let frame = CanvasWorldFrame::new([100_000.0, -100_000.0, 0.0], 1e-6).unwrap();
    let camera = source().camera.unwrap();
    let mut requests = vec![crate::canvas::RenderCanvasRequest {
        id: "exact-view".into(),
        rect: crate::canvas::PhysicalCanvasRect::new(4, 8, 100, 50),
        profile: crate::canvas::RenderCanvasProfile::Cad,
        clear_color: [0.2; 4],
        view_camera: Some(crate::canvas::RenderViewCamera {
            camera,
            cut_revision: 7,
            visibility_distance: Default::default(),
        }),
        auxiliary_outputs: Default::default(),
    }];
    let local = frame.localize_requests(&requests).unwrap();
    assert_eq!(local[0].view_camera.unwrap().cut_revision, 7);
    assert_eq!(local[0].rect, requests[0].rect);
    requests.push(requests[0].clone());
    requests[1].view_camera.as_mut().unwrap().camera.target = Some(camera.position);
    assert!(matches!(
        frame.localize_requests(&requests),
        Err(CanvasWorldError::InvalidCamera(_))
    ));
}

#[test]
fn world_selection_ray_translates_points_but_not_directions_or_length() {
    let frame = CanvasWorldFrame::new([100_000.0, -100_000.0, 0.0], 1e-6).unwrap();
    let local = CanvasSelectionRay {
        origin: [1.0 / 1024.0, 0.0, 6.0],
        direction: [0.0, 0.0, -1.0],
        maximum_distance: 10.0,
    };
    let world = frame.world_ray(local).unwrap();
    assert_eq!(world.origin, [100_000.000_976_562_5, -100_000.0, 6.0]);
    assert_eq!(world.direction, local.direction);
    assert_eq!(world.maximum_distance, local.maximum_distance);
}
