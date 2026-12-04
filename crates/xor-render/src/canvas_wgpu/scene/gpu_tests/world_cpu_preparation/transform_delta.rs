//! 世界候选消费后的真实 GPU 位姿更新；独立完整装配像素与实例共同作 oracle。
use super::*;
use crate::canvas_scene::{CanvasDeltaError, CanvasInstanceDelta, CanvasInstanceUpdate};

fn delta(renderer: &WgpuCanvasRenderer, updates: Vec<CanvasInstanceUpdate>) -> CanvasInstanceDelta {
    CanvasInstanceDelta {
        base_revision: renderer.scene_revision(),
        revision: renderer.scene_revision() + 1,
        updates,
    }
}

fn capture(renderer: &mut WgpuCanvasRenderer, context: &Arc<xor_gpu::GpuContext>) -> Vec<u8> {
    let request = fixture::request(
        "world-transform",
        PhysicalCanvasRect::new(0, 0, 128, 64),
        RenderCanvasProfile::Scene3D,
    );
    fixture::encode(renderer, context, [128, 64], &[request], 1, true, false)
        .unwrap()
        .submit(context)
        .output
}

#[test]
#[ignore = "真实 GPU：世界已选对象持续 TRS 不重建几何，Gizmo 与完整装配像素一致，拒绝原子性"]
fn world_transform_delta_reuses_geometry_and_rejects_full_or_invalid_updates_atomically() {
    let context = fixture::context();
    let config = fixture::config(SceneMsaaMode::Disabled, 256 << 20);
    let (mut local, assets) = fixture::triangle();
    local.objects[0].selected = true;
    let mut other = local.objects[0].clone();
    other.id = "other".into();
    other.selected = false;
    other.position = [3., 0., 0.];
    local.objects.push(other);
    let frame = CanvasWorldFrame::new([1_737_400., -100_000., 100_000.], 1e-6).unwrap();
    let source = support::world(&local, frame.origin());
    let mut actual = support::renderer(&context, config);
    let profile = actual
        .scene_cpu_profile()
        .unwrap()
        .for_request(CanvasGizmoMode::Move, frame);
    let prepared = profile
        .prepare_world(&source, &assets, &AtomicBool::new(false))
        .unwrap();
    let receipt = prepared.receipt();
    actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &source, &assets, frame)
        .unwrap();
    let baseline = capture(&mut actual, &context);
    assert_eq!(
        actual.diagnostics().preparation.scene_cpu_worker_receipt,
        Some(receipt)
    );
    assert_eq!(actual.gizmo_mode, CanvasGizmoMode::Move);
    assert!(!actual.scene.mesh.gizmo_instances.is_empty());
    assert!(actual.world_source_active);
    let objects = actual.scene_snapshot.objects.as_ptr();
    let vertices = actual.scene.mesh.vertices.as_ptr();
    let batches = actual.scene.mesh.batches.as_ptr();
    let page = actual.scene.mesh.geometry_pages[0].vertices.as_ptr();
    let charge = profile.owner.budget.used_bytes();
    let mut reference = support::renderer(&context, config);
    reference.set_gizmo_mode(CanvasGizmoMode::Move);
    reference.set_assets(&assets);
    let mut expected = local.clone();
    let mut previous = baseline;
    // 连续两次已消费的更新；第二次包含旋转和非均匀正缩放，不能仅证明一次平移。
    for (position, rotation, scale) in [
        ([0.25, 0.125, 0.], [0., 0., 0.], [1.; 3]),
        ([0.5, 0.25, 0.], [0., 0., 90.], [0.75, 1.25, 1.]),
    ] {
        let update = delta(
            &actual,
            vec![CanvasInstanceUpdate {
                object_id: "part".into(),
                position: Some(position),
                rotation_degrees: Some(rotation),
                scale: Some(scale),
                ..Default::default()
            }],
        );
        assert!(actual.try_apply_transform_delta(&update).unwrap());
        assert_eq!(actual.scene_revision(), update.revision);
        assert_eq!(actual.scene_snapshot.objects[0].position, position);
        let current = capture(&mut actual, &context);
        expected.objects[0].position = position;
        expected.objects[0].rotation_degrees = rotation;
        expected.objects[0].scale = scale;
        reference.set_scene(&expected);
        let oracle = capture(&mut reference, &context);
        assert_eq!(current, oracle, "原世界 GPU 实例必须与独立完整装配一致");
        assert_ne!(current, previous, "真实像素必须随位姿改变");
        previous = current;
        assert_eq!(actual.scene.mesh.instances, reference.scene.mesh.instances);
        assert_eq!(
            actual.scene.mesh.gizmo_instances,
            reference.scene.mesh.gizmo_instances
        );
        let diagnostics = actual.diagnostics();
        assert!(!diagnostics.scene_mesh_rebuilt);
        assert_eq!(diagnostics.uploaded_vertex_bytes, 0);
        assert!(diagnostics.uploaded_instance_bytes > 0);
        assert!(
            diagnostics.instance_records_updated >= 2,
            "对象与 Gizmo 均须更新"
        );
        assert_eq!(diagnostics.preparation.scene_cpu_worker_receipt, None);
        assert!(!actual.scene.cpu_preparation.pending);
        assert_eq!(actual.scene_snapshot.objects.as_ptr(), objects);
        assert_eq!(actual.scene.mesh.vertices.as_ptr(), vertices);
        assert_eq!(actual.scene.mesh.batches.as_ptr(), batches);
        assert_eq!(actual.scene.mesh.geometry_pages[0].vertices.as_ptr(), page);
        assert_eq!(profile.owner.budget.used_bytes(), charge);
        assert_eq!(actual.world_frame(), frame);
        assert!(actual.world_source_active);
        assert_eq!(actual.scene_snapshot(), &expected);
        assert!(Arc::ptr_eq(
            &actual.asset_snapshot.meshes[0].vertices,
            &assets.meshes[0].vertices
        ));
        assert_eq!(
            actual.scene_snapshot.objects[0].interaction_role,
            source.objects[0].interaction_role
        );
    }

    let stable = support::State::capture(&actual);
    let instances = actual.scene.mesh.instances.clone();
    // 改选择需要重建工具槽，镜像改变光栅批次；false 不能先修改原输入。
    for update in [
        CanvasInstanceUpdate {
            object_id: "part".into(),
            selected: Some(false),
            ..Default::default()
        },
        CanvasInstanceUpdate {
            object_id: "part".into(),
            scale: Some([-1., 1., 1.]),
            ..Default::default()
        },
    ] {
        let request = delta(&actual, vec![update]);
        assert!(!actual.try_apply_transform_delta(&request).unwrap());
        support::assert_unchanged(&actual, &stable);
        assert!(actual.pending_instances.is_empty());
        assert_eq!(actual.scene.mesh.instances, instances);
        assert!(actual.world_source_active);
    }
    // 合法首项后接非法尾项，不能出现部分写入；身份、有限性、可逆性分别拒绝。
    for bad in [
        CanvasInstanceUpdate {
            object_id: "missing".into(),
            position: Some([0.; 3]),
            ..Default::default()
        },
        CanvasInstanceUpdate {
            object_id: "other".into(),
            position: Some([f32::NAN; 3]),
            ..Default::default()
        },
        CanvasInstanceUpdate {
            object_id: "other".into(),
            scale: Some([0.; 3]),
            ..Default::default()
        },
    ] {
        let request = delta(
            &actual,
            vec![
                CanvasInstanceUpdate {
                    object_id: "part".into(),
                    position: Some([0.; 3]),
                    ..Default::default()
                },
                bad,
            ],
        );
        assert!(matches!(
            actual.try_apply_transform_delta(&request),
            Err(CanvasDeltaError::InvalidObject { .. })
        ));
        support::assert_unchanged(&actual, &stable);
        assert!(actual.pending_instances.is_empty());
        assert_eq!(actual.scene.mesh.instances, instances);
    }
    assert_eq!(capture(&mut actual, &context), previous);
    assert_eq!(actual.diagnostics().scene_upload_bytes(), 0);
    assert_eq!(actual.scene.mesh.vertices.as_ptr(), vertices);
    assert_eq!(actual.scene.mesh.batches.as_ptr(), batches);
    assert_eq!(actual.world_frame(), frame);
    assert!(actual.world_source_active);
}
