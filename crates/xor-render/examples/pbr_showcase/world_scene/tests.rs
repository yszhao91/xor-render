//! 实际示例装配与公开局部化往返；不以CPU结果宣称GPU图像等价。
use super::*;
use xor_render::{
    canvas::{CanvasAuxiliaryOutputs, PhysicalCanvasRect, RenderCanvasProfile},
    canvas_scene::{CanvasLightKind, CanvasSceneLight, CanvasSceneObject, CanvasSceneShape},
};

#[test]
fn pbr_world_placement_preserves_scene_camera_requests_and_local_geometry() {
    let mut object = CanvasSceneObject::new("model", CanvasSceneShape::Cube);
    object.position = [0.0, -0.75, 0.0];
    object.pick_path = vec![[-0.25, 0.5, 0.0], [0.25, 0.5, 0.0]];
    let local = CanvasSceneSnapshot {
        objects: vec![object],
        lights: vec![CanvasSceneLight::new("key", CanvasLightKind::Directional)],
        ..Default::default()
    };
    let camera = super::super::scene::camera(-30.0, 4.4);
    let views = [ShowcaseView {
        label: "view".into(),
        camera,
    }];
    let frame = CanvasWorldFrame::new([100_000.0, -100_000.0, 50_000.0], 0.001).unwrap();
    let world = WorldPlacement::new(frame, &local, &views).unwrap();
    assert_eq!(frame.localize(world.source()).unwrap(), local);
    let request = RenderCanvasRequest {
        id: "world".into(),
        rect: PhysicalCanvasRect::new(0, 0, 400, 300),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0; 4],
        auxiliary_outputs: CanvasAuxiliaryOutputs::NONE,
        view_camera: Some(RenderViewCamera {
            camera,
            cut_revision: 9,
            visibility_distance: Default::default(),
        }),
    };
    let original = request.clone();
    assert_eq!(
        frame.localize_requests(&[world.request(&request)]).unwrap(),
        vec![original]
    );
    assert_eq!(
        world.source().objects[0].position,
        [100_000.0, -100_000.75, 50_000.0]
    );
}

#[test]
fn pbr_world_roundtrip_reports_actual_f64_source_quantization_without_snapping_local_model() {
    // 来自真实DamagedHelmet归一化Y位移：100km处f64格距无法保存其最后一个局部f32位。
    let tiny_y = f32::from_bits(0xb730_7fff);
    let mut object = CanvasSceneObject::new("pbr-model", CanvasSceneShape::Cube);
    object.position = [0.0, tiny_y, 0.0];
    let local = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let original = local.clone();
    let frame = CanvasWorldFrame::new([100_000.0, -100_000.0, 50_000.0], 0.001).unwrap();
    let views = [ShowcaseView {
        label: "same-source".into(),
        camera: super::super::scene::camera(0.0, 4.4),
    }];
    let world = WorldPlacement::new(frame, &local, &views).unwrap();
    let localized = frame.localize(world.source()).unwrap();
    assert_eq!(local, original);
    assert_eq!(local.objects[0].position[1].to_bits(), 0xb730_7fff);
    assert_eq!(localized.objects[0].position[1].to_bits(), 0xb730_8000);
    assert_ne!(localized, local);
    assert!(!world.source_roundtrip.bit_exact);
    assert_eq!(world.source_roundtrip.compared_components, 9);
    assert_eq!(world.source_roundtrip.differences.len(), 1);
    let difference = &world.source_roundtrip.differences[0];
    assert_eq!(difference.location, "objects[pbr-model].position");
    assert_eq!(difference.axis, 1);
    assert_eq!(difference.source_bits, "0xb7307fff");
    assert_eq!(difference.localized_bits, "0xb7308000");
    let error = (f64::from(localized.objects[0].position[1]) - f64::from(tiny_y)).abs();
    assert_eq!(world.source_roundtrip.max_abs_delta, error);
    assert_eq!(difference.abs_delta, error);
    assert!(error > 0.0 && error < frame.maximum_local_error());
    let report = world.summary();
    assert_eq!(report["source_roundtrip"]["bit_exact"], false);
    assert_eq!(report["source_roundtrip"]["differences"][0]["axis"], 1);
}
