//! 权威恢复沿旧账号联合准入种子和新六表；观测句柄必须携原分配凭证。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：取消恢复沿同场景表账号保留所有旧六表observer，退款后fresh逐字节图像"]
fn cancelled_full_scene_recovers_with_old_table_owners_on_same_account() {
    let (device, queue) = device(false);
    let mut renderer = renderer(&device, 65, 1 << 20);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    renderer.set_scene(&fixture(257));
    let cancelled = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let old = owners(&renderer);
    let current = memory(&renderer).current_capacity_bytes;
    let budget = budget(&renderer);
    drop(cancelled);
    let frame = renderer.upload_pool.begin(&device).unwrap();
    assert!(frame.scene_rebuild_required);
    drop(frame);
    assert_eq!(budget.used_bytes(), current);
    let recovered = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    for ((buffer, lease), (old_buffer, old_lease)) in owners(&renderer).iter().zip(&old) {
        assert_ne!(buffer, old_buffer);
        assert!(!lease.same_allocation(old_lease));
        assert_eq!(lease.bytes(), buffer.size());
    }
    assert_eq!(
        budget.used_bytes(),
        current * 2,
        "新版本所有六表收费且旧observer未释放"
    );
    drop(old);
    let actual = recovered.submit(&device, &queue);
    compare(
        "scene-tables-recovery",
        &actual,
        &fresh(&device, &queue, &fixture(257)),
    );
    settle(&mut renderer, &device);
    assert_eq!(budget.used_bytes(), current);
}
