//! 同view稳态与全取消恢复分开；恢复换owner，view缩减只更换实际active集合。
use super::*;

pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    fixed: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    old: &o::Owners,
    name: &str,
) {
    let label = format!("e64-distance-{name}-cancel-recovery");
    let views = fixture::views(scene, [Some(3.5), Some(6.0)]);
    let active = actual.scene.draw_count_active_views;
    assert_eq!(views.len(), 3);
    assert!(active[..2].iter().all(|value| *value));
    assert!(active[2..].iter().all(|value| !value));
    assert!(!actual.upload_pool.scene_recovery_pending());
    let abandoned = f::encode(actual, context, &views).unwrap();
    old.same(actual);
    assert_eq!(actual.scene.draw_count_active_views, active);
    // 唯一未提交encoder直接丢弃；begin将走既有全取消权威恢复，不能冒充稳态。
    drop(abandoned);
    assert!(actual.upload_pool.scene_recovery_pending());
    let recovered = f::draw(actual, context, &views);
    let expected = f::draw(fixed, context, &views);
    f::equal(&label, &recovered, &expected);
    old.replaced(actual);
    assert!(!actual.upload_pool.scene_recovery_pending());
    assert_eq!(actual.scene.draw_count_active_views, active);
    observation::verify(actual, context, scene, &views, &label);

    // 恢复后的同配置必须重新进入稳定域：Buffer、lease与BG全部按原严格helper相等。
    let owners = o::Owners::new(actual);
    let steady = f::draw(actual, context, &views);
    f::equal(&format!("{label}-steady"), &steady, &expected);
    owners.same(actual);
    assert_eq!(actual.scene.draw_count_active_views, active);
    if actual.scene.lod_enabled {
        // 单Scene排除CAD direct线数，且旧Game槽不能因仍持owner被误判本帧有效。
        let one = &views[..1];
        let image = f::draw(actual, context, one);
        let reference = f::draw(fixed, context, one);
        f::equal("e64-distance-lod-mixed-selection-scene", &image, &reference);
        owners.same(actual);
        assert!(actual.scene.lod_active_views[0]);
        assert!(actual.scene.lod_active_views[1..]
            .iter()
            .all(|value| !value));
        assert!(actual.scene.draw_count_active_views[0]);
        assert!(actual.scene.draw_count_active_views[1..]
            .iter()
            .all(|value| !value));
        assert!(actual.diagnostics().work.indirect_indexed_draw_calls > 0);
        assert!(
            actual.diagnostics().work.submitted_lines > 0,
            "选择高亮的base有序边线必须保留，不受表面距离移除"
        );

        // 恢复3view时重算两独立集合，不得借单view遗留Count；layout仍是固定16槽。
        let restored = f::draw(actual, context, &views);
        let reference = f::draw(fixed, context, &views);
        let restored_label = "e64-distance-lod-restored-independent-views";
        f::equal(restored_label, &restored, &reference);
        owners.same(actual);
        assert_eq!(actual.scene.draw_count_active_views, active);
        observation::verify(actual, context, scene, &views, restored_label);
    }
    f::json(
        &format!("{label}-owners"),
        serde_json::json!({
            "effective_views":3,"count_active_views":active,
            "steady_owner_identity_equal":true,"all_cancel_pending":true,
            "authoritative_recovery_owner_changed":true,"pending_after_recovery":false,
            "recovered_steady_owner_identity_equal":true,
            "lod_view_switch":actual.scene.lod_enabled.then_some("3→1→3，仅active集合变化；实际同source/Count/LOD owner严格相等"),
            "FPS":null
        }),
    );
}
