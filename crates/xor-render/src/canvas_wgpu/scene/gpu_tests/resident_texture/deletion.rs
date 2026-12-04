//! 删除权威key切换实际checker，旧BG/host读者的原分配不能提前退款。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：删除paint后真实missing checker，旧红host图像不变且旧费用直到最后reader释放"]
fn deletion_uses_checker_and_keeps_old_actual_material_readers_charged() {
    let (device, queue) = device(false);
    let scene = fixtures::scene();
    let assets = fixtures::assets([180, 30, 20, 255], 1, [37, 19], true);
    let mut renderer = make(&device, &scene, &assets, BASELINE + 3648);
    let original = draw(&mut renderer, &device, &queue);
    compare(
        "resident-delete-prior-red",
        &original,
        &scene,
        &assets,
        &device,
        &queue,
    );
    settle(&mut renderer, &device);
    let held_red = encode(&mut renderer, &device, &queue).unwrap();
    assert_eq!(texture_upload_bytes(&renderer), 0);
    let mut deleted = assets.clone();
    deleted.textures.clear();
    renderer.set_assets(&deleted);
    let missing = encode(&mut renderer, &device, &queue).unwrap();
    assert_current(&renderer, 0, 4, 4);
    assert_eq!(renderer.diagnostics().resident_textures, 0);
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 3648
    );
    let checker = owner(&renderer, "paint");
    let bank = bank(&renderer);
    assert_eq!(checker.0, bank[3].0);
    assert!(checker.1.same_allocation(&bank[3].1));
    assert_eq!(raw::mip(&checker, 0, &device, &queue), fixtures::checker());
    drop((checker, bank));
    // raw读只提交自己的命令；旧红和checker生产命令仍严格按编码顺序提交。
    let red = held_red.submit(&device, &queue);
    frame::compare("resident-delete-held-red", &red, &original);
    let actual = missing.submit(&device, &queue);
    compare(
        "resident-delete-checker",
        &actual,
        &scene,
        &deleted,
        &device,
        &queue,
    );
    assert_ne!(actual.hdr, original.hdr);
    settle(&mut renderer, &device);
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE
    );
}
