//! Delta 的真实生产消费、修订冲突、原子失败与在帧间合并。

use super::*;
use crate::canvas_scene::{CanvasDeltaError, CanvasInstanceDelta, CanvasInstanceUpdate};

fn delta(renderer: &WgpuCanvasRenderer, updates: Vec<CanvasInstanceUpdate>) -> CanvasInstanceDelta {
    let base_revision = renderer.scene_revision();
    CanvasInstanceDelta {
        base_revision,
        revision: base_revision + 1,
        updates,
    }
}

#[test]
#[ignore = "真实 GPU：十万对象 Delta 不复制快照或重组批次"]
fn delta_updates_one_percent_without_reallocating_scene_storage() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    renderer.replace_scene(CanvasSceneSnapshot {
        objects: (0..100_000)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position = [(i % 1000) as f32 * 3.0, 0.0, (i / 1000) as f32 * 3.0];
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    });
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().instance_records_updated, 100_000);
    let objects_pointer = renderer.scene_snapshot.objects.as_ptr();
    let vertex_pointer = renderer.scene.mesh.vertices.as_ptr();
    let batch_pointer = renderer.scene.mesh.batches.as_ptr();
    let update = delta(
        &renderer,
        (0..1000)
            .map(|i| CanvasInstanceUpdate {
                object_id: format!("part-{i}"),
                selected: Some(true),
                ..Default::default()
            })
            .collect(),
    );
    renderer.apply_instance_delta(&update).unwrap();
    render_frame(&mut renderer, &device, &queue);
    let metadata_bytes = 1000 * super::super::gpu_scene::TABLE_STRIDES[3];
    assert_eq!(
        renderer.diagnostics().uploaded_instance_bytes,
        metadata_bytes
    );
    assert_eq!(renderer.diagnostics().instance_records_updated, 1000);
    assert_eq!(renderer.diagnostics().instance_write_calls, 1);
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
    assert!(!renderer.diagnostics().scene_lighting_updated);
    assert!(!renderer.diagnostics().scene_bounds_rebuilt);
    assert_eq!(renderer.diagnostics().bounds_objects_updated, 0);
    assert_eq!(renderer.scene_snapshot.objects.as_ptr(), objects_pointer);
    assert_eq!(renderer.scene.mesh.vertices.as_ptr(), vertex_pointer);
    assert_eq!(renderer.scene.mesh.batches.as_ptr(), batch_pointer);
    assert!(matches!(
        renderer.apply_instance_delta(&update),
        Err(CanvasDeltaError::RevisionConflict { .. })
    ));
    renderer
        .apply_instance_delta(&delta(
            &renderer,
            (0..1000)
                .map(|i| CanvasInstanceUpdate {
                    object_id: format!("part-{i}"),
                    hovered: Some(true),
                    ..Default::default()
                })
                .collect(),
        ))
        .unwrap();
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(
        renderer.diagnostics().uploaded_instance_bytes,
        metadata_bytes
    );
    assert_eq!(renderer.diagnostics().instance_records_updated, 1000);
    assert_eq!(renderer.diagnostics().instance_write_calls, 1);
    assert_eq!(renderer.diagnostics().uploaded_material_parameter_bytes, 0);
    assert_eq!(renderer.scene.mesh.vertices.as_ptr(), vertex_pointer);
    assert_eq!(renderer.scene.mesh.batches.as_ptr(), batch_pointer);
    for height in [2.0, 3.0] {
        let update = delta(
            &renderer,
            vec![CanvasInstanceUpdate {
                object_id: "part-50000".into(),
                position: Some([0.0, height, 150.0]),
                ..Default::default()
            }],
        );
        renderer.apply_instance_delta(&update).unwrap();
    }
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, 112);
    assert_eq!(renderer.diagnostics().instance_records_updated, 1);
    assert_eq!(renderer.scene_snapshot.objects[50_000].position[1], 3.0);
    assert_eq!(renderer.diagnostics().bounds_objects_updated, 1);
    assert!(renderer.diagnostics().bounds_nodes_visited <= 17);
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
    assert_eq!(renderer.diagnostics().instance_buffer_update_cpu_ns, 0);
}

#[test]
#[ignore = "真实 GPU：Delta 失败原子性及 Gizmo 结构变化回退"]
fn invalid_delta_is_atomic_and_gizmo_updates_keep_geometry_correct() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    renderer.replace_scene(CanvasSceneSnapshot {
        objects: vec![
            CanvasSceneObject::new("part", CanvasSceneShape::Cube),
            CanvasSceneObject::new("other", CanvasSceneShape::Cube),
        ],
        ..Default::default()
    });
    render_frame(&mut renderer, &device, &queue);
    let revision = renderer.scene_revision();
    let original = renderer.scene_snapshot.clone();
    let gap = CanvasInstanceDelta {
        base_revision: revision,
        revision: revision + 2,
        updates: vec![],
    };
    assert_eq!(
        renderer.apply_instance_delta(&gap),
        Err(CanvasDeltaError::NonSequentialRevision)
    );
    assert_eq!(renderer.scene_revision(), revision);
    for bad in [
        CanvasInstanceUpdate {
            object_id: "other".into(),
            scale: Some([0.0; 3]),
            ..Default::default()
        },
        CanvasInstanceUpdate {
            object_id: "missing".into(),
            selected: Some(true),
            ..Default::default()
        },
        CanvasInstanceUpdate {
            object_id: "other".into(),
            position: Some([f32::NAN; 3]),
            ..Default::default()
        },
        CanvasInstanceUpdate {
            object_id: "other".into(),
            material_surface: Some(crate::production::RenderMaterialSurface {
                roughness: f32::NAN,
                ..Default::default()
            }),
            ..Default::default()
        },
    ] {
        let update = delta(
            &renderer,
            vec![
                CanvasInstanceUpdate {
                    object_id: "part".into(),
                    position: Some([1.0; 3]),
                    hovered: Some(true),
                    ..Default::default()
                },
                bad,
            ],
        );
        assert!(renderer.apply_instance_delta(&update).is_err());
        assert_eq!(renderer.scene_revision(), revision);
        assert_eq!(renderer.scene_snapshot, original);
        assert!(renderer.pending_instances.is_empty());
    }
    let no_op = delta(
        &renderer,
        vec![CanvasInstanceUpdate {
            object_id: "part".into(),
            selected: Some(false),
            ..Default::default()
        }],
    );
    renderer.apply_instance_delta(&no_op).unwrap();
    assert!(renderer.pending_instances.is_empty());
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Move);
    render_frame(&mut renderer, &device, &queue);
    let update = delta(
        &renderer,
        vec![CanvasInstanceUpdate {
            object_id: "part".into(),
            selected: Some(true),
            ..Default::default()
        }],
    );
    renderer.apply_instance_delta(&update).unwrap();
    render_frame(&mut renderer, &device, &queue);
    assert!(renderer.diagnostics().scene_mesh_rebuilt);
    assert!(renderer.diagnostics().uploaded_vertex_bytes > 0);
    assert!(renderer
        .scene
        .mesh
        .instance_objects
        .iter()
        .any(Option::is_none));
    assert!(renderer.pending_instances.is_empty());
}
