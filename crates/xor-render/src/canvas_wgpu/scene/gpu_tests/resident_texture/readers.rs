//! 更早纯读取host命令不随完成prefix提前退款，也不被后继重放无限继承。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：64/96/128三版本峰值欠1B拒绝，较早host纯读释放后retry真实fresh"]
fn completed_prefix_preserves_earlier_pure_reader_until_host_drop() {
    let (device, queue) = device(false);
    let scene = fixtures::scene();
    let a = fixtures::assets([180, 30, 20, 255], 1, [64, 64], true);
    let b = fixtures::assets([20, 180, 30, 255], 2, [96, 96], true);
    let c = fixtures::assets([30, 20, 180, 255], 3, [128, 128], true);
    assert_eq!(
        [
            fixtures::cost(&a.textures[0]),
            fixtures::cost(&b.textures[0]),
            fixtures::cost(&c.textures[0])
        ],
        [21844, 49144, 87380]
    );
    let quota = 158635;
    let mut renderer = make(&device, &scene, &a, quota);
    let first = draw(&mut renderer, &device, &queue);
    compare("resident-reader-red", &first, &scene, &a, &device, &queue);
    settle(&mut renderer, &device);
    let held_a = encode(&mut renderer, &device, &queue).unwrap();
    assert_eq!(
        texture_upload_bytes(&renderer),
        0,
        "held必须只读旧纹理，不能用旧transfer替代读者"
    );
    renderer.set_assets(&b);
    let second = draw(&mut renderer, &device, &queue);
    compare(
        "resident-reader-green",
        &second,
        &scene,
        &b,
        &device,
        &queue,
    );
    assert_ne!(second.hdr, first.hdr);
    settle(&mut renderer, &device);
    assert_eq!(
        renderer.upload_pool.test_pending_transfer_count(),
        0,
        "B完成清prefix，A仍由host持有"
    );
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 21844 + 49144
    );
    renderer.set_assets(&c);
    let before = state::HeldState::capture(&renderer);
    let index = renderer.diagnostics().frame_index;
    assert_budget_error(
        rejection(&mut renderer, &device, &queue),
        87380,
        71256,
        quota,
    );
    before.assert_unchanged(&renderer);
    assert!(renderer.assets_dirty);
    assert_eq!(renderer.diagnostics().frame_index, index);
    assert_eq!(renderer.scene.resident_texture_budget.used_bytes(), 71256);
    drop(held_a); // 禁止晚于B提交旧A；释放它检验真实host最后读者退款。
    assert_eq!(renderer.scene.resident_texture_budget.used_bytes(), 49412);
    drop(before);
    let third = draw(&mut renderer, &device, &queue);
    compare(
        "resident-reader-retry-blue",
        &third,
        &scene,
        &c,
        &device,
        &queue,
    );
    assert_ne!(third.hdr, second.hdr);
    settle(&mut renderer, &device);
    assert_current(&renderer, 87380, 5, 12);
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        87648,
        "A未被B纯重放继承，旧B也已退款"
    );
    raw::assert_asset(
        &owner(&renderer, "paint"),
        &c.textures[0],
        &device,
        &queue,
        "resident-reader-blue",
    );
}
