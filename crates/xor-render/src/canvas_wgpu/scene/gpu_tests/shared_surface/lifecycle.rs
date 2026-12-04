//! 延迟提交与真实取消后读取当时源目录；NoRender不将旧atlas冒充新输出。
use super::*;

#[test]
#[ignore = "真实GPU：辅助按需mask、异步ID旧源映射、取消恢复及非法尺寸拒绝原子性"]
fn shared_surface_demand_identity_and_cancellation_are_atomic() {
    let context = fixture::context(false);
    let mut renderer = fixture::renderer(&context, SceneMsaaMode::Msaa4x, 2);
    let (mut original_scene, _) = fixture::scene_assets();
    for index in 0..65536 {
        let mut object =
            CanvasSceneObject::new(format!("a-hidden-{index:05}"), CanvasSceneShape::Plane);
        object.visible = false;
        object.renderable = false;
        object.cast_shadows = false;
        original_scene.objects.push(object);
    }
    renderer.set_scene(&original_scene);
    let mut requests = fixture::requests(ALL);
    requests[1].auxiliary_outputs = CanvasAuxiliaryOutputs {
        normal_roughness: true,
        ..Default::default()
    };
    let pending = encode(&mut renderer, &context, EXTENT, &requests).unwrap();
    let original_revision = renderer.scene_revision;
    let mut scene = original_scene;
    scene.objects.reverse();
    for object in &mut scene.objects {
        object.id = format!("renamed-{}", object.id);
    }
    renderer.set_scene(&scene);
    // 新场景发布不能改变未提交复制票据的CPU名字目录。
    let next = encode(&mut renderer, &context, EXTENT, &fixture::requests(ALL)).unwrap();
    let (_, old_copies, old_hits) = submit(pending, &context, "e65-shared-old-held");
    assert_eq!(old_copies.len(), 2);
    assert!(
        old_copies[0].3.iter().any(|token| *token > 65535),
        "整数ID必须实际跨16bit边界"
    );
    assert!(
        old_copies[1].1.is_empty() && old_copies[1].3.is_empty() && !old_copies[1].2.is_empty()
    );
    for hit in old_hits {
        assert_eq!(hit.metadata.scene_revision, original_revision);
        assert!(matches!(
            hit.object_id.as_deref(),
            Some("front-original" | "back-original")
        ));
    }
    let (_, _, new_hits) = submit(next, &context, "e65-shared-new-source");
    let before_cancel = new_hits[0].metadata.identity_generation;
    for hit in new_hits {
        assert!(hit.object_id.as_ref().unwrap().starts_with("renamed-"));
    }

    drop(encode(&mut renderer, &context, [100, 50], &fixture::requests(ALL)).unwrap());
    assert!(renderer.upload_pool.scene_recovery_pending());
    // 实际encoder析构触发取消；下一render须在正常旧source目录之外重建并保输出有效。
    let (_, _, recovered) = submit(
        encode(&mut renderer, &context, EXTENT, &fixture::requests(ALL)).unwrap(),
        &context,
        "e65-shared-cancel-recovery",
    );
    assert!(recovered
        .iter()
        .all(|hit| hit.object_id.as_ref().unwrap().starts_with("renamed-")));
    let recovery_generation = recovered[0].metadata.identity_generation;
    assert_ne!(
        before_cancel, recovery_generation,
        "取消恢复须发布新的身份Buffer租约"
    );
    assert!(!renderer.upload_pool.scene_recovery_pending());
    let (_, _, stable) = submit(
        encode(&mut renderer, &context, EXTENT, &fixture::requests(ALL)).unwrap(),
        &context,
        "e65-shared-steady-identity",
    );
    assert!(stable
        .iter()
        .all(|hit| hit.metadata.identity_generation == recovery_generation));
    let no_render = encode(&mut renderer, &context, [0, 0], &fixture::requests(ALL)).unwrap();
    assert!(no_render.consumer.copies.is_empty() && no_render.consumer.queries.is_empty());
    drop(no_render);

    let active = renderer.scene.targets.as_ref().unwrap().hdr.clone();
    let frame_index = renderer.diagnostics().frame_index;
    let before = renderer.scene.target_budget.used_bytes();
    let invalid_extent = [context.device().limits().max_texture_dimension_2d + 1, 1];
    let result = encode_metadata(
        &mut renderer,
        &context,
        EXTENT,
        invalid_extent,
        &fixture::requests(ALL),
    );
    assert!(result.is_err());
    assert_eq!(renderer.diagnostics().frame_index, frame_index);
    assert_eq!(renderer.scene.targets.as_ref().unwrap().hdr, active);
    assert!(renderer.scene.target_budget.used_bytes() <= before);
}
