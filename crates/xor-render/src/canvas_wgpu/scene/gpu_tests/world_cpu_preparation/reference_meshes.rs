//! 原世界CPU→GPU发布链的真实网格参考命中、失败保旧和退役；不另装拾取三角。
use super::*;

#[test]
#[ignore = "真实GPU：静态资产BVH随世界候选提交，错误来源保旧、rebase与移除退役"]
fn world_cpu_mesh_reference_uses_installed_source_and_retires_with_scene() {
    let context = fixture::context();
    let config = fixture::config(SceneMsaaMode::Disabled, 256 << 20);
    let (mut local, assets) = fixture::triangle();
    let key = local.objects[0].mesh_asset.clone().unwrap();
    local.objects[0].pick_triangles = Arc::new(Vec::new());
    local.objects[0].pick_path.clear();
    local.objects[0].selectable = false;
    let old_frame = CanvasWorldFrame::new([100_000.; 3], 1e-6).unwrap();
    let source = support::world(&local, old_frame.origin());
    let mut actual = support::renderer(&context, config);
    let profile = actual
        .scene_cpu_profile()
        .unwrap()
        .for_request(CanvasGizmoMode::Hidden, old_frame);
    let prepared = profile
        .prepare_world(&source, &assets, &AtomicBool::new(false))
        .unwrap();
    actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &source, &assets, old_frame)
        .unwrap();
    let baseline = support::capture(&mut actual, &context, "world-reference-installed");
    let query = fixture::request(
        "reference",
        PhysicalCanvasRect::new(0, 0, 64, 32),
        RenderCanvasProfile::Scene3D,
    );
    let hit = actual
        .query_view_front_surface_reference(&query, [0.5, 0.5], None)
        .unwrap();
    assert!(hit.pointer_surface_blocked_reason.is_none());
    assert_eq!(
        hit.picked_object_id.as_deref(),
        Some(local.objects[0].id.as_str())
    );
    assert!(hit.picked_world_position.is_some());
    assert!(!hit.selection_requested);
    assert!(actual.scene.reference_mesh_query().mesh(&key).is_some());
    let used = profile.owner.budget.used_bytes();

    let next_frame = CanvasWorldFrame::new([1_737_400., 0., 0.], 1e-6).unwrap();
    let next_source = support::world(&local, next_frame.origin());
    let next_profile = profile.for_request(CanvasGizmoMode::Hidden, next_frame);
    let prepared = next_profile
        .prepare_world(&next_source, &assets, &AtomicBool::new(false))
        .unwrap();
    let mut wrong = assets.clone();
    wrong.meshes[0].vertices = wrong.meshes[0].vertices.to_vec().into();
    assert!(actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &next_source, &wrong, next_frame)
        .is_err());
    assert_eq!(actual.world_frame(), old_frame);
    assert_eq!(profile.owner.budget.used_bytes(), used);
    assert_eq!(
        actual
            .query_view_front_surface_reference(&query, [0.5, 0.5], None)
            .unwrap()
            .picked_world_position,
        hit.picked_world_position
    );
    assert_eq!(
        support::capture(
            &mut actual,
            &context,
            "world-reference-rejected-preserves-old"
        ),
        baseline
    );

    let prepared = next_profile
        .prepare_world(&next_source, &assets, &AtomicBool::new(false))
        .unwrap();
    actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &next_source, &assets, next_frame)
        .unwrap();
    assert_eq!(
        support::capture(&mut actual, &context, "world-reference-rebased"),
        baseline
    );
    assert_eq!(actual.world_frame(), next_frame);
    assert_eq!(
        actual
            .query_view_front_surface_reference(&query, [0.5, 0.5], None)
            .unwrap()
            .picked_world_position,
        hit.picked_world_position
    );

    let mut empty = next_source;
    empty.objects.clear();
    let prepared = next_profile
        .prepare_world(&empty, &assets, &AtomicBool::new(false))
        .unwrap();
    actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &empty, &assets, next_frame)
        .unwrap();
    let render = fixture::request(
        "empty",
        PhysicalCanvasRect::new(0, 0, 64, 32),
        RenderCanvasProfile::Game,
    );
    fixture::encode(&mut actual, &context, [64, 32], &[render], 1, true, false)
        .unwrap()
        .submit(&context);
    assert!(actual.scene.reference_mesh_query().mesh(&key).is_none());
    assert!(actual
        .query_view_front_surface_reference(&query, [0.5, 0.5], None)
        .unwrap()
        .picked_object_id
        .is_none());
    assert!(profile.owner.budget.used_bytes() < used);
}
