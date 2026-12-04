//! 独立毫米显微场景：位移必须改变真实像素，不能仅验证CPU源值。
use super::*;

pub(super) fn observe(context: &Arc<xor_gpu::GpuContext>) {
    let unit = 1.0 / 1024.0;
    let (mut local, assets) = surface::fixture::scene_assets();
    local.objects.truncate(1);
    local.objects[0].scale = [unit; 3];
    local.objects[0].position = [unit, -unit * 0.5, 0.0];
    local.camera.as_mut().unwrap().projection =
        crate::canvas_scene::CanvasProjection::Orthographic {
            vertical_size: 2.8 * unit,
            near: 0.1,
            far: 10.0,
        };
    let mut requests = support::requests(&local);
    requests.truncate(1);
    requests[0].rect = PhysicalCanvasRect::new(0, 0, surface::EXTENT[0], surface::EXTENT[1]);
    let world_views = support::world_requests(&requests, ORIGIN);
    let source = support::world(&local, ORIGIN);
    let frame = CanvasWorldFrame::new(ORIGIN, 1e-6).unwrap();
    let displacement: [f64; 3] =
        std::array::from_fn(|axis| source.objects[0].position[axis] - ORIGIN[axis]);
    assert_eq!(displacement, [f64::from(unit), -f64::from(unit) * 0.5, 0.0]);
    assert_eq!(source.objects[0].position[0] as f32 - ORIGIN[0] as f32, 0.0);
    assert_eq!(frame.localize(&source).unwrap(), local);

    let config = support::config(SceneMsaaMode::Disabled, 0);
    let mut actual = support::renderer(context, &assets, config);
    let mut reference = support::renderer(context, &assets, config);
    actual.set_world_scene(&source, frame).unwrap();
    reference.set_scene(&local);
    let a = support::submit(
        support::encode_world(&mut actual, context, &world_views, surface::EXTENT).unwrap(),
        context,
        "e66-microscope-actual",
    );
    let b = support::submit(
        support::encode_local(&mut reference, context, &requests),
        context,
        "e66-microscope-reference",
    );
    evidence::facts("e66-microscope-facts", &actual, &a);
    evidence::equal(&a, &b, "e66-microscope");
    reconstruction::observe("e66-microscope-position", &a, &source, &world_views, frame);

    let mut zero = local.clone();
    zero.objects[0].position = [0.0; 3];
    reference.set_scene(&zero);
    let baseline = support::submit(
        support::encode_local(&mut reference, context, &requests),
        context,
        "e66-microscope-zero-displacement",
    );
    evidence::json(
        "e66-microscope-source",
        serde_json::json!({"world_origin":ORIGIN,"source_position":source.objects[0].position,
            "source_displacement":displacement,"model_scale":unit,
            "vertical_size":2.8 * unit,"samples":1,"route":"Direct",
            "rgba_changed":a.frame.0 != baseline.frame.0,"hdr_changed":a.hdr != baseline.hdr,
            "actual_nonbackground_pixels":a.frame.1[0].3.iter().filter(|id| **id != 0).count(),
            "scope":"约0.9765625mm位移可见，非完整100km同屏精度"}),
    );
    assert_ne!(a.frame.0, baseline.frame.0, "毫米位移必须改变真实RGBA");
    assert_ne!(a.hdr, baseline.hdr, "毫米位移必须改变真实HDR");
    assert!(a.frame.1[0].3.iter().any(|id| *id != 0));
    assert!(baseline.frame.1[0].3.iter().any(|id| *id != 0));
}
