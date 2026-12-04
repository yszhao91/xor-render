//! 同逻辑修订更换内容仍窄COW；旧帧和已删除的原根继续持自己的实际分配。
use super::*;

#[test]
#[ignore = "实际GPU：共享别名COW、旧Pending读回、删除原根、真实lease寿命"]
fn physical_texture_sharing_keeps_old_frames_and_reuses_deleted_ready_root() {
    let ctx = io::context(false);
    let (scene, mut assets) = input();
    let mut actual = f::renderer(
        &ctx,
        &scene,
        &assets,
        ProductionRendererConfig {
            resident_texture_budget_bytes: 436,
            ..f::config()
        },
    );
    let before = f::draw(&mut actual, &ctx);
    f::settle(&mut actual, &ctx);
    let budget = actual.scene.resident_texture_budget.clone();
    let old = owner(&actual, ALIAS);
    let held = f::encode(&mut actual, &ctx, true).unwrap();
    assets.textures[1] = alias_texture(7, [30, 220, 70, 255]);
    actual.set_assets(&assets);
    let next = f::encode(&mut actual, &ctx, true).unwrap();
    let changed = owner(&actual, ALIAS);
    let stable = owner(&actual, "revision-image");
    assert_ne!(changed.0, old.0);
    assert!(!changed.1.same_allocation(&old.1));
    assert_eq!(stable.0, old.0);
    assert!(stable.1.same_allocation(&old.1));
    assert_eq!(budget.used_bytes(), 436, "两个真实版本各收费一次");
    io::equal("physical-sharing-held-old", &held.submit(&ctx), &before);
    let changed_capture = next.submit(&ctx);
    assert_ne!(changed_capture.hdr, before.hdr);
    payload(&ctx, &stable.0, assets.textures[0].mips[0].rgba8.as_ref());
    payload(&ctx, &changed.0, assets.textures[1].mips[0].rgba8.as_ref());
    f::reference(
        &actual,
        &ctx,
        &scene,
        &assets,
        &changed_capture,
        "physical-sharing-cow-fresh",
    );
    f::settle(&mut actual, &ctx);
    drop((changed, stable));

    // 本批移除原根键同时新增另一个别名；准入必须冻结Ready资源而非提交后查旧键。
    let mut next_scene = scene.clone();
    for object in &mut next_scene.objects[..12] {
        object.material.inline_textures.emissive = Some("new-root-name".into());
    }
    assets.textures[0].key = "new-root-name".into();
    actual.set_assets(&assets);
    actual.set_scene(&next_scene);
    let renamed = f::draw(&mut actual, &ctx);
    let renamed_owner = owner(&actual, "new-root-name");
    assert_eq!(renamed_owner.0, old.0);
    assert!(renamed_owner.1.same_allocation(&old.1));
    io::equal("physical-sharing-deleted-root", &renamed, &changed_capture);
    f::settle(&mut actual, &ctx);
    drop(actual);
    super::super::super::target_budget::support::wait(ctx.device());
    assert_eq!(
        budget.used_bytes(),
        84,
        "仅外部旧owner与同资源别名仍保原费用"
    );
    drop(renamed_owner);
    assert_eq!(budget.used_bytes(), 84);
    drop(old);
    assert_eq!(budget.used_bytes(), 0);
}
