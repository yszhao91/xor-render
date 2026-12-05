//! 实际设备上的位姿、世界拾取曲线、边界与完整图像一致性。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

#[test]
#[ignore = "真实 GPU：局部位姿的拾取/边界与完整图像同源"]
fn pose_delta_refits_picking_bounds_and_matches_full_image() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
    object.pick_path = vec![[0.0; 3], [1.0, 0.0, 0.0]];
    renderer.replace_scene(CanvasSceneSnapshot {
        objects: vec![object],
        lights: vec![crate::canvas_scene::CanvasSceneLight::new(
            "sun",
            crate::canvas_scene::CanvasLightKind::Directional,
        )],
        ..Default::default()
    });
    render_frame(&mut renderer, &device, &queue);
    let vertices = renderer.scene.mesh.vertices.as_ptr();
    let nodes_memory = renderer
        .diagnostics()
        .scene_buffer_memory
        .cpu_bounds_capacity_bytes;
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "part".into(),
                position: Some([1.0, 0.5, 0.0]),
                rotation_degrees: Some([0.0, 0.0, 90.0]),
                scale: Some([2.0, 0.5, 1.0]),
                selected: None,
                material_surface: None,
                hovered: None,
                layers: None,
                lighting_layers: None,
                shadow_caster_policy: None,
            }],
        })
        .unwrap();
    let changed = &renderer.scene_snapshot.objects[0];
    for (actual, expected) in changed
        .pick_path
        .iter()
        .zip([[1.0, 0.5, 0.0], [1.0, 2.5, 0.0]])
    {
        for axis in 0..3 {
            assert!((actual[axis] - expected[axis]).abs() < 1e-5);
        }
    }
    let output = render_frame(&mut renderer, &device, &queue);
    let incremental = super::image::pixels(&output, &device, &queue);
    assert_eq!(renderer.diagnostics().bounds_objects_updated, 1);
    assert!(!renderer.diagnostics().scene_bounds_rebuilt);
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, 112);
    assert_eq!(renderer.scene.mesh.vertices.as_ptr(), vertices);
    assert_eq!(
        renderer
            .diagnostics()
            .scene_buffer_memory
            .cpu_bounds_capacity_bytes,
        nodes_memory
    );
    let snapshot = renderer.scene_snapshot.clone();
    let mut rebuilt = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    rebuilt.set_scene(&snapshot);
    let output = render_frame(&mut rebuilt, &device, &queue);
    assert_eq!(incremental, super::image::pixels(&output, &device, &queue));
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().bounds_objects_updated, 0);
    assert_eq!(renderer.diagnostics().bounds_nodes_visited, 0);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
}
