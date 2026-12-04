//! 新caster域联合早拒绝、空视口失效、旧owner与真实取消恢复，一个集中合同。
use super::{fixture as f, *};
mod support;
use support::*;

#[test]
#[ignore = "真实GPU：caster共享预算、NoRender几何替换和取消恢复，旧owner最后释放"]
fn shadow_casters_shared_budget_no_render_and_cancel_recover_atomically() {
    let ctx = f::context(false);
    let (source, assets) = f::input();
    let views = f::views(&source);
    let mut cfg = f::config(true, false);
    cfg.geometry_page_bytes = 1 << 20;
    let mut actual = f::renderer(&ctx, &source, &assets, cfg);
    let warm = f::draw(&mut actual, &ctx, &views);
    settle(&mut actual, &ctx);
    let initial = actual.scene.visibility_memory();
    assert!(initial.shadow_caster_capacity_bytes > 0);
    assert!(initial.current_capacity_bytes > initial.shadow_caster_capacity_bytes);
    assert_eq!(initial.live_capacity_bytes, initial.current_capacity_bytes);
    reject_before_commit(
        &ctx,
        &source,
        &assets,
        &views,
        cfg,
        initial.current_capacity_bytes - 1,
    );

    let budget = actual.scene.visibility_budget.clone();
    let old = resources(&actual);
    let old_bytes: u64 = old.iter().map(|(_, lease)| lease.bytes()).sum();
    let original_args = f::words(&ctx, &old[5].0, "e57-life-old-args-before");
    let held = encode(&mut actual, &ctx, &views, true).unwrap();
    let command = held.encoder.finish();
    let old_counts = (
        actual.scene.mesh.instances.len(),
        actual.scene.mesh.base_bins.len(),
    );
    let mut sphere = source.clone();
    for object in &mut sphere.objects {
        if object.shape == CanvasSceneShape::Cube {
            object.shape = CanvasSceneShape::Sphere;
        }
    }
    let rendered_index = actual.diagnostics().frame_index;
    actual.set_scene(&sphere);
    let empty = encode(&mut actual, &ctx, &[], false).unwrap();
    assert_eq!(
        actual.upload_pool.test_last_read_resource_count(),
        0,
        "NoRender不继承旧caster的实际纯读"
    );
    empty.submit(&ctx);
    settle(&mut actual, &ctx);
    assert_eq!(
        old_counts,
        (
            actual.scene.mesh.instances.len(),
            actual.scene.mesh.base_bins.len()
        )
    );
    assert!(
        actual.scene.shadow_casters.is_none(),
        "空视口提交不同几何必须失效旧目录"
    );
    assert!(!actual.scene.shadow_casters_active);
    // 原图缓存描述最近成功Render；空视口不执行它，也不推进Render统计。
    assert_eq!(actual.diagnostics().frame_index, rendered_index);
    assert!(
        budget.used_bytes() >= old_bytes,
        "旧host/成对GPU句柄仍沿原账号收费"
    );
    let changed = f::draw(&mut actual, &ctx, &views);
    let now = resources(&actual);
    for ((_, before), (_, after)) in old.iter().zip(&now) {
        assert!(
            !before.same_allocation(after),
            "再次Render不能复用旧catalog"
        );
    }
    compare_fresh(
        &ctx,
        &sphere,
        &assets,
        &views,
        cfg,
        &actual,
        &changed,
        "e57-life-no-render-sphere",
    );
    assert_ne!(changed.hdr, warm.hdr, "几何替换须实际影响HDR");
    assert_eq!(
        f::words(&ctx, &old[5].0, "e57-life-old-args-after"),
        original_args
    );
    drop(now);
    drop(old);
    drop(command);
    drop((held.output, held.hdr));
    settle(&mut actual, &ctx);
    assert_eq!(actual.scene.visibility_memory().retained_capacity_bytes, 0);

    actual.set_scene(&source);
    let canceled = encode(&mut actual, &ctx, &views, true).unwrap();
    let canceled_owners = resources(&actual);
    // 取消区间禁止回读和隐式submit；下一帧必须从权威场景重建全目录。
    drop(canceled);
    let recovered = f::draw(&mut actual, &ctx, &views);
    let restored = resources(&actual);
    for ((old_buffer, before), (new_buffer, after)) in canceled_owners.iter().zip(&restored) {
        assert_ne!(old_buffer, new_buffer);
        assert!(!before.same_allocation(after));
    }
    compare_fresh(
        &ctx,
        &source,
        &assets,
        &views,
        cfg,
        &actual,
        &recovered,
        "e57-life-cancel-recovery",
    );
    f::save("e57-life-recovered", &actual, &recovered);
    drop(canceled_owners);
    drop(restored);
    settle(&mut actual, &ctx);
    let final_memory = actual.scene.visibility_memory();
    assert_eq!(
        final_memory.live_capacity_bytes,
        final_memory.current_capacity_bytes
    );
    f::json(
        "e57-life-ledger",
        serde_json::json!({
            "initial": initial, "final": final_memory,
            "old_caster_bytes":old_bytes,"account_limit":budget.limit_bytes(),
            "same_account":true,"performance":"UNMEASURED"
        }),
    );
    drop(actual);
    assert_eq!(budget.used_bytes(), 0, "最后owner结束后同一账本归零");
    f::json(
        "e57-life-final-owner",
        serde_json::json!({"live_bytes":budget.used_bytes()}),
    );
}
