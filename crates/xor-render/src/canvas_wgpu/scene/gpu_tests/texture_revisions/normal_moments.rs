//! 真实统计Texture、普通修订窄COW、oldBG与取消恢复；一个实际GPU综合。
use super::{fixture as f, owners::*, *};
mod budget;
mod fixture;
mod lifecycle;
mod observation;
#[test]
#[ignore = "实际GPU：原源矩配对/同尾RGBA16F/actual208B flags/旧BG/取消/原quota"]
fn normal_statistical_pairs_use_real_tail_bindings_and_keep_all_live_owners() {
    let ctx = io::context(false);
    let (mut scene, mut assets) = fixture::input(1);
    let mut actual = fixture::renderer(&ctx, &scene, &assets, fixture::config());
    let baseline = f::draw(&mut actual, &ctx);
    f::settle(&mut actual, &ctx);
    let accounts = Ledgers::new(&actual);
    let directories = Directories::new(&actual);
    let quota = actual.scene.resident_texture_budget.clone();
    observation::pair(&actual, &ctx, &assets, "e72-pair-v1");
    assert_eq!(
        observation::words(&actual, &ctx, None, "e72-word-v1"),
        [3, 0, 1f32.to_bits(), 1f32.to_bits()]
    );
    assert_eq!(quota.used_bytes(), 384);
    assert_eq!(super::contracts::cache_capacity(&actual), 384);
    let old = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_bindings_with_resources();
    let old_planes = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_normal_moment_planes(Some("revision-image"))
        .unwrap();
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
        .test_normal_moment_planes(Some("revision-image"))
        .unwrap();
    for (old, new) in old_planes.iter().zip(&current) {
        assert_ne!(old.0, new.0);
        assert!(!old.1.same_allocation(&new.1));
    }
    io::equal("e72-pair-old-held", &held.submit(&ctx), &baseline);
    let changed = next.submit(&ctx);
    assert_ne!(baseline.hdr, changed.hdr, "实际法线修订必须改变主图");
    fixture::reference(
        &actual,
        &ctx,
        &scene,
        &assets,
        &changed,
        "e72-pair-new-fresh",
    );
    observation::pair(&actual, &ctx, &assets, "e72-pair-v2");
    assert_eq!(
        observation::words(&actual, &ctx, None, "e72-word-v2"),
        [11, 0, 1f32.to_bits(), 1f32.to_bits()]
    );
    assert_eq!(
        observation::words(&actual, &ctx, Some(&old[0].0), "e72-word-old-bg"),
        [3, 0, 1f32.to_bits(), 1f32.to_bits()]
    );
    f::settle(&mut actual, &ctx);
    assert_eq!(quota.used_bytes(), 484);
    drop(old_planes);
    assert_eq!(quota.used_bytes(), 484, "oldBG仍强持实际统计pair票据");
    drop(old);
    assert_eq!(
        quota.used_bytes(),
        384,
        "最后旧读者退出仅退款原100B作者+pair"
    );
    drop(current);
    lifecycle::verify(&mut actual, &ctx, &mut scene, &mut assets);
    drop((directories, actual));
    super::super::target_budget::support::wait(ctx.device());
    accounts.zero();
    budget::verify(&ctx, &scene, &assets);
    // 旧Geometric模式即使有合法侧载也不分配统计Texture/bank，不切14-entry族。
    let mut legacy_config = fixture::config();
    legacy_config.specular_aa = SpecularAaMode::Geometric;
    let mut legacy = fixture::renderer(&ctx, &scene, &assets, legacy_config);
    f::draw(&mut legacy, &ctx);
    let cache = legacy.scene.materials.as_ref().unwrap();
    assert!(cache
        .test_normal_moment_planes(Some("revision-image"))
        .is_none());
    assert_eq!(cache.resident_stats().current_capacity_bytes, 288);
}
