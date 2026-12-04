//! 几何Copy依赖与纯读寿命分别保留；恢复仍按当前活旧资源加新空基线准入。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：全部取消后旧几何保留，权威恢复的新seed/全上传及fresh图像"]
fn cancelled_geometry_growth_recovers_without_reusing_cancelled_contents() {
    let (device, queue) = device(false);
    let current_bytes = capacities(&device, 2);
    let mut renderer = renderer(&device, 1, current_bytes * 3 + 16);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    let (_, assets) = fixture(2);
    renderer.set_assets(&assets);
    let cancelled = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert_eq!(actual_capacity(&renderer), current_bytes);
    let old_handles = page_snapshot(&renderer);
    // 测试观察者也是真实GPU句柄owner，必须同时保留同allocation收费凭证。
    let old_leases = renderer.scene.geometry_pages.test_leases();
    let old_ids = lease_ids(&renderer);
    drop(cancelled);
    let frame = renderer.upload_pool.begin(&device).unwrap();
    assert!(frame.scene_rebuild_required);
    drop(frame);
    assert_eq!(
        renderer.scene.geometry_pages.budget().used_bytes(),
        current_bytes
    );
    let recovered = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert!(!same_geometry(&renderer, &old_handles));
    assert_ne!(lease_ids(&renderer), old_ids);
    drop((old_handles, old_leases));
    assert!(renderer.diagnostics().uploaded_vertex_bytes > 0);
    assert!(renderer.diagnostics().uploaded_index_bytes > 0);
    let actual = recovered.submit(&device, &queue);
    compare(
        "geometry-cancel-recover",
        &actual,
        &fresh(&device, &queue, 2),
    );
    settle(&mut renderer, &device);
    assert_eq!(
        renderer.scene.geometry_pages.budget().used_bytes(),
        current_bytes
    );
}

#[test]
#[ignore = "真实GPU：NoRender重放共享几何真实Copy时仍保留旧分配到空host最后owner"]
fn no_render_replay_keeps_real_geometry_copy_dependencies_charged() {
    let (device, queue) = device(false);
    let mut renderer = renderer(&device, 1, 1 << 20);
    let original = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let bytes = actual_capacity(&renderer);
    let budget = renderer.scene.geometry_pages.budget().clone();
    let transfers = renderer.upload_pool.test_pending_transfer_count();
    assert!(transfers > 2);
    let empty = encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    let held_empty = empty.encoder.finish();
    drop(original);
    let final_empty =
        encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    queue.submit([final_empty.encoder.finish()]);
    wait(&device);
    settle(&mut renderer, &device);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        bytes,
        "空host仍可执行其旧VB/IB复制，不可提前退款"
    );
    drop(held_empty);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
#[ignore = "真实GPU：纯读geometry不被NoRender重放继承，后命令完成清理前缀后最后host释放"]
fn no_render_replay_does_not_inherit_geometry_pure_read_owners() {
    let (device, queue) = device(false);
    let mut renderer = renderer(&device, 1, 1 << 20);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    let original = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert_eq!(renderer.diagnostics().uploaded_vertex_bytes, 0);
    assert_eq!(renderer.diagnostics().uploaded_index_bytes, 0);
    let budget = renderer.scene.geometry_pages.budget().clone();
    let bytes = actual_capacity(&renderer);
    let empty = encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    let held_empty = empty.encoder.finish();
    drop(original);
    let final_empty =
        encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    queue.submit([final_empty.encoder.finish()]);
    wait(&device);
    settle(&mut renderer, &device);
    assert_eq!(budget.used_bytes(), bytes);
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        0,
        "空host复制了Uniform，不能继承旧几何光栅读者"
    );
    drop(held_empty);
}
