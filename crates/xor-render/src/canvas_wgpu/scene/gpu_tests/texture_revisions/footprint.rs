//! 一次实际GPU综合：新采样域不生成统计Texture，作者尾和旧读者收费不变。
use super::{fixture as f, owners::*, *};
mod budget;
mod fixture;
mod lifecycle;
mod observation;

#[test]
#[ignore = "实际GPU：TextureFootprint原tail/12-entry真实UB/旧BG/COW/NoRender/取消/原quota"]
fn footprint_uses_only_author_tail_and_preserves_transaction_owners() {
    let ctx = io::context(false);
    let (mut scene, mut assets) = fixture::input(1);
    let mut actual = fixture::renderer(&ctx, &scene, &assets, fixture::config());
    let baseline = f::draw(&mut actual, &ctx);
    f::settle(&mut actual, &ctx);
    let accounts = Ledgers::new(&actual);
    let environment_budget = actual.scene.environment.test_budget();
    let directories = Directories::new(&actual);
    let quota = actual.scene.resident_texture_budget.clone();
    observation::tail(&actual, &ctx, &assets, "e73-tail-v1");
    assert_eq!(
        observation::words(&actual, &ctx, None, "e73-word-v1"),
        [0, 0, 1f32.to_bits(), 1f32.to_bits()]
    );
    let old_groups = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_bindings_with_resources();
    let old = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource("revision-image");
    let held = f::encode(&mut actual, &ctx, true).unwrap();
    fixture::replace(&mut assets, 2);
    actual.set_assets(&assets);
    assert!(!actual.assets_dirty && actual.texture_residency_dirty);
    let next = f::encode(&mut actual, &ctx, true).unwrap();
    f::no_geometry_upload(&actual, true);
    directories.same(&actual, true);
    let current = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource("revision-image");
    assert_ne!(old.0, current.0);
    assert!(!old.1.same_allocation(&current.1));
    io::equal("e73-old-held", &held.submit(&ctx), &baseline);
    let changed = next.submit(&ctx);
    assert_ne!(baseline.hdr, changed.hdr, "原normal修订必须影响主图");
    fixture::reference(&actual, &ctx, &scene, &assets, &changed, "e73-new-fresh");
    observation::tail(&actual, &ctx, &assets, "e73-tail-v2");
    assert_eq!(
        observation::words(&actual, &ctx, Some(&old_groups[0].0), "e73-word-old-bg"),
        [0, 0, 1f32.to_bits(), 1f32.to_bits()]
    );
    f::settle(&mut actual, &ctx);
    assert_eq!(quota.used_bytes(), 308, "旧normal20B仍按原票据收费");
    drop(old);
    assert_eq!(quota.used_bytes(), 308, "实际旧BG仍持原normal owner");
    drop(old_groups);
    assert_eq!(quota.used_bytes(), 288, "最后旧读者只退作者尾20B");
    drop(current);
    lifecycle::verify(&mut actual, &ctx, &mut scene, &mut assets);
    drop((directories, actual));
    super::super::target_budget::support::wait(ctx.device());
    accounts.zero();
    assert_eq!(environment_budget.used_bytes(), 0, "第九原环境账本最终归零");
    accounts.save("e73-final-ledgers");
    f::json(
        "e73-final-environment",
        serde_json::json!({
            "environment_used":environment_budget.used_bytes(),
            "environment_limit":environment_budget.limit_bytes(),
            "scope":"原九账本独立读取，非跨域原子合计"
        }),
    );
    budget::verify(&ctx, &scene, &assets);
}
