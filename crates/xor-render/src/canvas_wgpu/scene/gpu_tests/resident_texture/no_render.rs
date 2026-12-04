//! 空视口可以提交权威资产copy，但不得继承旧生产材质的actual-read票据。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：NoRender重放旧uniform不继承旧Texture纯读，实际新copy目标仍持费到最后owner"]
fn no_render_replay_does_not_inherit_old_material_actual_reads() {
    let (device, queue) = device(false);
    let scene = fixtures::scene();
    let a = fixtures::assets([180, 30, 20, 255], 1, [37, 19], true);
    let b = fixtures::assets([30, 20, 180, 255], 2, [64, 64], true);
    let mut renderer = make(&device, &scene, &a, 1024 * 1024);
    let original = draw(&mut renderer, &device, &queue);
    compare(
        "resident-empty-prior",
        &original,
        &scene,
        &a,
        &device,
        &queue,
    );
    settle(&mut renderer, &device);
    let actual_reader = encode(&mut renderer, &device, &queue).unwrap();
    assert_eq!(texture_upload_bytes(&renderer), 0);
    assert_eq!(
        renderer.upload_pool.test_pending_transfer_count(),
        2,
        "旧帧只有Scene/Post实际uniform复制"
    );
    renderer.set_assets(&b);
    let first_empty =
        frame::encode_requests(&mut renderer, &device, &queue, EXTENT, EXTENT, &[]).unwrap();
    assert!(first_empty.hdr.is_none());
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 3648 + 21844
    );
    let held_empty = first_empty.encoder.finish();
    drop(actual_reader);
    let second_empty =
        frame::encode_requests(&mut renderer, &device, &queue, EXTENT, EXTENT, &[]).unwrap();
    queue.submit([second_empty.encoder.finish()]);
    frame::wait(&device);
    settle(&mut renderer, &device);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    assert_current(&renderer, 21844, 5, 11);
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 21844,
        "host仍持空帧，旧纯读A必须已退款"
    );
    let actual = draw(&mut renderer, &device, &queue);
    compare(
        "resident-empty-authority-blue",
        &actual,
        &scene,
        &b,
        &device,
        &queue,
    );
    settle(&mut renderer, &device);
    let budget = renderer.scene.resident_texture_budget.clone();
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        21844,
        "空帧仍持实际B TextureCopy目标；未消费bank不能被继承"
    );
    drop(held_empty);
    assert_eq!(budget.used_bytes(), 0);
}
