//! 同源线实例的原位交互/TRS更新，不重传共享几何。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};
use std::sync::Arc;
#[test]
#[ignore = "真实GPU：原生线独立选中与TRS delta保共享VB/IB页"]
fn authored_line_native_selection_and_pose_delta_keep_shared_geometry_and_other_instance_color() {
    let context = shared_surface::fixture::context(false);
    let (mut scene, assets) = fixture::scene();
    scene.objects[1].position = [0.0, 10.0 * 2.8 / 48.0, 0.0];
    let mut renderer = fixture::renderer(&context, SceneMsaaMode::Disabled, &scene, &assets);
    let requests = fixture::requests(&scene);
    let before = shared_surface::submit(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests).unwrap(),
        &context,
        "native-line-delta-before",
    );
    let vertices = renderer.scene.mesh.vertices.as_ptr();
    let pages = Arc::clone(renderer.scene.geometry_pages.layout());
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "near-source".into(),
                selected: Some(true),
                position: Some([0.1, 0.0, 0.0]),
                ..Default::default()
            }],
        })
        .unwrap();
    let after = shared_surface::submit(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests).unwrap(),
        &context,
        "native-line-delta-after",
    );
    assert_eq!(renderer.scene.mesh.vertices.as_ptr(), vertices);
    assert!(Arc::ptr_eq(&pages, renderer.scene.geometry_pages.layout()));
    let d = renderer.diagnostics();
    assert_eq!(d.uploaded_vertex_bytes + d.uploaded_index_bytes, 0);
    assert!(!d.scene_mesh_rebuilt);
    assert_eq!(d.instance_records_updated, 1);
    let pixel =
        |bytes: &[u8], row: usize| bytes[(row * 96 + 60) * 4..(row * 96 + 60) * 4 + 4].to_vec();
    assert_ne!(
        pixel(&before.0, 24),
        pixel(&after.0, 24),
        "CAD选中仅改变实际近线，不能丢输入标志"
    );
    for (a, b) in pixel(&before.0, 14).iter().zip(pixel(&after.0, 14)) {
        assert!(a.abs_diff(b) <= 2, "另一共享源实例不能染成选中颜色");
    }
}
