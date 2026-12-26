//! 未提交host不能因后帧已完成被复用；真正取消+GC后可恢复同Texture且不抬quota。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：旧host last-owner全额收费、低原额度拒绝、真实取消后原Texture重用"]
fn attachment_pool_held_host_rejects_before_mutation_and_cancel_unlocks_original_texture() {
    let context = context();
    let device = context.device();
    let seed = super::super::target_budget::support::uniform_capacity(device) + 4;
    let a = [32, 24];
    let b = [48, 32];
    let limit =
        seed + 8 + 12 * (u64::from(a[0]) * u64::from(a[1]) + u64::from(b[0]) * u64::from(b[1]));
    let mut renderer = renderer(&context, limit);
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        seed - 4,
        "Disabled阴影fallback仅在首个有效帧创建"
    );
    encode(&mut renderer, &context, a, true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    let original = renderer.scene.targets.as_ref().unwrap().test_hdr_owner();
    let held = encode(&mut renderer, &context, a, true).unwrap();
    encode(&mut renderer, &context, b, true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    assert_eq!(renderer.scene.target_budget.used_bytes(), limit);
    let current = renderer.scene.targets.as_ref().unwrap().test_hdr_owner();
    let revision = renderer.scene_revision();
    let before = renderer.scene.target_pool.snapshot();
    assert!(matches!(encode(&mut renderer, &context, a, true),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { resource:"生产帧附件",
            requested_bytes, reserved_bytes, max_bytes })
            if requested_bytes == 12 * u64::from(a[0]) * u64::from(a[1])
                && reserved_bytes == limit && max_bytes == limit));
    assert_eq!(renderer.scene_revision(), revision);
    assert!(std::sync::Weak::ptr_eq(
        &current,
        &renderer.scene.targets.as_ref().unwrap().test_hdr_owner()
    ));
    assert_eq!(
        renderer.scene.target_pool.snapshot().created_textures,
        before.created_textures
    );
    assert_eq!(renderer.scene.target_budget.used_bytes(), limit);
    // 后完成帧并没有释放仍在host手里的原命令；真正Drop才让票据最后读者退役。
    drop(held);
    settle(&mut renderer, &context);
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        limit,
        "安全闲置池仍收费"
    );
    let retried = encode(&mut renderer, &context, a, true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    let reused = renderer.scene.targets.as_ref().unwrap().test_hdr_owner();
    assert!(std::sync::Weak::ptr_eq(&original, &reused));
    assert_eq!(
        original.upgrade().unwrap().texture(),
        renderer.scene.targets.as_ref().unwrap().hdr.texture()
    );
    assert_eq!(
        renderer.scene.target_pool.snapshot().created_textures,
        before.created_textures
    );
    assert_fresh("attachment-pool-cancel-retry", &retried, &context, a);
    let budget = renderer.scene.target_budget.clone();
    save_facts(
        "attachment-pool-cancel",
        &renderer,
        serde_json::json!({
            "quota":limit,"reserved_before":limit,"requested_rejected":12*u64::from(a[0])*u64::from(a[1]),
            "real_host_cancel":true,"actual_original_texture_reused":true,
            "created":renderer.scene.target_pool.snapshot().created_textures,
            "reused":renderer.scene.target_pool.snapshot().reused_textures
        }),
    );
    drop(renderer);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
#[ignore = "真实GPU：跨分辨率历史申请不能驱逐在途读者，释放后同额度可重试"]
fn attachment_pool_history_reservation_collects_only_after_last_host() {
    let context = context();
    let fixed = super::super::target_budget::support::uniform_capacity(context.device()) + 4 + 8;
    // 两个尺寸仅有 HDR 与深度随像素增长，每像素 12 B。
    let old = 64 * 48 * 12;
    let limit = fixed + old + 32 * 24 * 12;
    let mut renderer = renderer(&context, limit);
    let budget = renderer.scene.target_budget.clone();
    encode(&mut renderer, &context, [64, 48], true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    let held = encode(&mut renderer, &context, [64, 48], true).unwrap();
    let previous = renderer.scene.targets.as_ref().unwrap().test_hdr_owner();
    encode(&mut renderer, &context, [32, 24], true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    let current = renderer.scene.targets.as_ref().unwrap().test_hdr_owner();
    let history = 2 * 17 * 32 * 24 + 4096;
    assert_eq!(budget.used_bytes(), limit);
    assert!(
        renderer
            .scene
            .target_pool
            .reserve(&budget, history)
            .is_err()
    );
    assert!(previous.upgrade().is_some());
    drop(held);
    settle(&mut renderer, &context);
    assert_eq!(renderer.scene.target_pool.idle_bytes(), old);
    let ticket = renderer
        .scene
        .target_pool
        .reserve(&budget, history)
        .unwrap();
    assert_eq!(budget.used_bytes(), limit - old + history);
    assert_eq!(renderer.scene.target_pool.snapshot().evicted_textures, 2);
    assert!(previous.upgrade().is_none());
    assert!(current.upgrade().is_some());
    drop(ticket);
    let actual = encode(&mut renderer, &context, [32, 24], true)
        .unwrap()
        .submit(&context);
    assert_fresh(
        "attachment-pool-history-pressure",
        &actual,
        &context,
        [32, 24],
    );
    drop(renderer);
    assert_eq!(budget.used_bytes(), 0);
}
