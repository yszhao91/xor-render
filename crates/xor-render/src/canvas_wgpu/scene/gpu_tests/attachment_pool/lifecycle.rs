//! A→B→A实际Texture相等；strong BG观察与NoRender分别验证忙碌/无消费。
use super::support::*;

#[test]
#[ignore = "真实GPU：附件池真Texture往返复用、旧BG阻断、空视图0创建/读取及全live收费"]
fn attachment_pool_reuses_original_texture_after_last_reader_and_keeps_idle_charge() {
    let context = context();
    let mut renderer = renderer(&context, u64::MAX);
    let budget = renderer.scene.target_budget.clone();
    // 构造时只有Scene/Post uniform；首个有效帧另建4B Disabled阴影fallback。
    let fixed = budget.used_bytes() + 4;
    let a = [64, 48];
    let b = [80, 56];
    encode(&mut renderer, &context, a, true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    let original = renderer.scene.targets.as_ref().unwrap().test_hdr_owner();
    let original_id = original.upgrade().unwrap().lease().id();
    encode(&mut renderer, &context, b, true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    let before = renderer.scene.target_pool.snapshot();
    assert_eq!(
        before.idle_textures, 2,
        "A的HDR/Depth已退役，零bank仍由B读取"
    );
    let returned = encode(&mut renderer, &context, a, true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    let reused = renderer.scene.targets.as_ref().unwrap().test_hdr_owner();
    assert!(std::sync::Weak::ptr_eq(&original, &reused));
    let old = original.upgrade().unwrap();
    assert_eq!(old.lease().id(), original_id);
    assert_eq!(
        old.texture(),
        renderer.scene.targets.as_ref().unwrap().hdr.texture(),
        "验证真实Texture句柄而非费用或Arc浅拷贝"
    );
    drop(old);
    assert_eq!(
        renderer.scene.target_pool.snapshot().created_textures,
        before.created_textures
    );
    assert_eq!(
        budget.used_bytes(),
        fixed + 8 + 12 * (u64::from(a[0]) * u64::from(a[1]) + u64::from(b[0]) * u64::from(b[1]))
    );
    assert_fresh("attachment-pool-return-a", &returned, &context, a);

    // 原BG持raw TextureView及同allocation票据，足以阻止即使Arc只在池里的资源回用。
    let held_bg = super::super::target_budget::support::target_bindings(&renderer);
    encode(&mut renderer, &context, b, true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    let blocked = encode(&mut renderer, &context, a, true)
        .unwrap()
        .submit(&context);
    settle(&mut renderer, &context);
    let replacement = renderer.scene.targets.as_ref().unwrap().test_hdr_owner();
    assert!(!std::sync::Weak::ptr_eq(&original, &replacement));
    assert_ne!(
        original.upgrade().unwrap().texture(),
        replacement.upgrade().unwrap().texture()
    );
    assert_fresh("attachment-pool-old-bg", &blocked, &context, a);
    drop(held_bg);
    let before_empty = renderer.scene.target_pool.snapshot();
    let held_empty = encode(&mut renderer, &context, b, false).unwrap();
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    let after_empty = renderer.scene.target_pool.snapshot();
    assert_eq!(
        (after_empty.created_textures, after_empty.reused_textures),
        (before_empty.created_textures, before_empty.reused_textures)
    );
    save_facts(
        "attachment-pool-lifecycle",
        &renderer,
        serde_json::json!({
            "original_allocation_id":original_id, "actual_texture_identity_reused":true,
            "old_bg_blocked_reuse":true, "idle_stays_charged":true,
            "cached_bytes":after_empty.cached_bytes,"idle_bytes":after_empty.idle_bytes,
            "created":after_empty.created_textures,"reused":after_empty.reused_textures,
            "no_render_read_resources":0
        }),
    );
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        0,
        "已settle的旧池随renderer释放，NoRender不继承附件读者"
    );
    drop(held_empty);
}
