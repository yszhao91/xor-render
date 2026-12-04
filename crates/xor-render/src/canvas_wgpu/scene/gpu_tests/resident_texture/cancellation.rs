//! 部分取消保留实际TextureCopy目标；全部取消强制同修订权威重传且先预算后恢复。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：取消中间上传后后继重放实际旧目标保持收费，完成清prefix后退款"]
fn partial_cancel_keeps_old_transfer_target_until_successor_completion() {
    let (device, queue) = device(false);
    let scene = fixtures::scene();
    let a = fixtures::assets([180, 30, 20, 255], 1, [32, 32], true);
    let b = fixtures::assets([20, 180, 30, 255], 2, [64, 64], true);
    let c = fixtures::assets([30, 20, 180, 255], 3, [128, 128], true);
    let mut renderer = make(&device, &scene, &a, 1024 * 1024);
    let original = draw(&mut renderer, &device, &queue);
    compare(
        "resident-partial-prior",
        &original,
        &scene,
        &a,
        &device,
        &queue,
    );
    settle(&mut renderer, &device);
    renderer.set_assets(&b);
    let cancelled = encode(&mut renderer, &device, &queue).unwrap();
    let b_owner = owner(&renderer, "paint");
    renderer.set_assets(&c);
    let latest = encode(&mut renderer, &device, &queue).unwrap();
    let c_owner = owner(&renderer, "paint");
    assert_ne!(c_owner.0, b_owner.0);
    assert!(!c_owner.1.same_allocation(&b_owner.1));
    assert!(renderer.diagnostics().replayed_upload_bytes >= fixtures::padded(&b.textures[0]));
    drop((cancelled, b_owner));
    // 不持任何旧Texture仪表：B费用只能由真实copy journal/后继dependency继续拥有。
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 21844 + 87380
    );
    assert_current(&renderer, 87380, 5, 12);
    let actual = latest.submit(&device, &queue);
    compare(
        "resident-partial-latest",
        &actual,
        &scene,
        &c,
        &device,
        &queue,
    );
    assert_ne!(actual.hdr, original.hdr);
    raw::assert_asset(
        &c_owner,
        &c.textures[0],
        &device,
        &queue,
        "resident-partial-authority",
    );
    settle(&mut renderer, &device);
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 87380
    );
    drop(c_owner);
}

#[test]
#[ignore = "真实GPU：全取消两次预算拒绝在reset前且rebuild持续，同revision权威重传与bank身份稳定"]
fn all_cancel_preserves_bank_and_rebuild_request_across_two_early_rejections() {
    let (device, queue) = device(false);
    let scene = fixtures::scene();
    let a = fixtures::assets([180, 30, 20, 255], 1, [37, 19], false);
    let b = fixtures::assets([20, 180, 30, 255], 2, [37, 19], false);
    let quota = BASELINE + 3 * 2812 - 1;
    let mut renderer = make(&device, &scene, &a, quota);
    let original = draw(&mut renderer, &device, &queue);
    compare(
        "resident-all-cancel-original",
        &original,
        &scene,
        &a,
        &device,
        &queue,
    );
    settle(&mut renderer, &device);
    let old_observer = owner(&renderer, "paint");
    let bank_before = bank(&renderer);
    renderer.set_assets(&b);
    drop(encode(&mut renderer, &device, &queue).unwrap());
    assert!(
        !renderer.assets_dirty,
        "取消前已编码缓存仍是同revision，恢复必须强制重传"
    );
    let cancelled_version = owner(&renderer, "paint");
    let before = state::HeldState::capture(&renderer);
    let frame_index = renderer.diagnostics().frame_index;
    for _ in 0..2 {
        assert_budget_error(
            rejection(&mut renderer, &device, &queue),
            2812,
            BASELINE + 2 * 2812,
            quota,
        );
        before.assert_unchanged(&renderer);
        assert_eq!(renderer.diagnostics().frame_index, frame_index);
        let uploads = renderer.upload_pool.begin(&device).unwrap();
        assert!(
            uploads.scene_rebuild_required,
            "拒绝不能ack持久权威重建请求"
        );
        drop(uploads);
        assert_eq!(
            renderer.scene.resident_texture_budget.used_bytes(),
            BASELINE + 2 * 2812
        );
    }
    raw::assert_asset(
        &old_observer,
        &a.textures[0],
        &device,
        &queue,
        "resident-all-cancel-old-reader",
    );
    drop(old_observer);
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 2812
    );
    let actual = draw(&mut renderer, &device, &queue);
    compare(
        "resident-all-cancel-authoritative-retry",
        &actual,
        &scene,
        &b,
        &device,
        &queue,
    );
    assert_ne!(actual.hdr, original.hdr);
    assert_eq!(
        texture_upload_bytes(&renderer),
        256 * 19,
        "同revision必须真正重录源texture copy"
    );
    let recreated = owner(&renderer, "paint");
    assert_ne!(recreated.0, cancelled_version.0);
    assert!(!recreated.1.same_allocation(&cancelled_version.1));
    for (actual, old) in bank(&renderer).iter().zip(&bank_before) {
        assert_eq!(actual.0, old.0);
        assert!(actual.1.same_allocation(&old.1));
    }
    raw::assert_asset(
        &recreated,
        &b.textures[0],
        &device,
        &queue,
        "resident-all-cancel-new-reader",
    );
    drop((before, cancelled_version, recreated, bank_before));
    settle(&mut renderer, &device);
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 2812
    );
    let uploads = renderer.upload_pool.begin(&device).unwrap();
    assert!(!uploads.scene_rebuild_required);
}
