//! 纯读取帧同样保留收费；完成前缀清理不能释放宿主仍拥有的更早命令。
use super::{super::*, support::wait};
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceBudgetError},
    uploads::FrameUploadPool,
};

#[test]
#[ignore = "真实GPU：零传输帧去重保留凭证，跨预算域不会因id相同漏保留"]
fn pure_read_guards_deduplicate_aliases_and_keep_distinct_budget_domains() {
    let (device, queue) = device(false);
    for submitted in [false, true] {
        let mut pool = FrameUploadPool::new(&device, 65536, 8);
        let (first_budget, first) = ResourceBudget::with_initial(64, 64);
        let (second_budget, second) = ResourceBudget::with_initial(64, 64);
        assert_eq!(first.id(), second.id());
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut frame = pool.begin(&device).unwrap();
        frame.retain_resource(first.clone());
        frame.retain_resource(first.clone());
        frame.retain_resource(second.clone());
        assert_eq!(first.reference_count(), 2, "同凭证只保留一份帧引用");
        assert_eq!(
            second.reference_count(),
            2,
            "同数值id的另一个预算域必须保留"
        );
        assert_eq!(
            (frame.bytes, frame.copy_commands, frame.scatter_dispatches),
            (0, 0, 0)
        );
        frame.finish(&mut encoder);
        drop(frame);
        drop(first);
        drop(second);
        assert_eq!(
            (first_budget.used_bytes(), second_budget.used_bytes()),
            (64, 64)
        );
        if submitted {
            queue.submit([encoder.finish()]);
            wait(&device);
        } else {
            drop(encoder);
        }
        // 完成/丢弃标记仅供pool清理日志；在清理前，日志仍拥有最后凭证。
        assert_eq!(
            (first_budget.used_bytes(), second_budget.used_bytes()),
            (64, 64)
        );
        drop(pool.begin(&device).unwrap());
        assert_eq!(
            (first_budget.used_bytes(), second_budget.used_bytes()),
            (0, 0)
        );
    }
}

#[test]
#[ignore = "真实GPU：后帧完成清理前缀时，更早未提交命令仍保留旧分配收费"]
fn completed_prefix_cleanup_keeps_earlier_host_owned_command_charged() {
    let (device, queue) = device(false);
    let mut pool = FrameUploadPool::new(&device, 65536, 2);
    let (budget, old) = ResourceBudget::with_initial(128, 64);
    let mut reserved = budget.reserve(64).unwrap();
    let new = reserved.lease(64).unwrap();
    drop(reserved);
    let mut earlier = device.create_command_encoder(&Default::default());
    let mut first = pool.begin(&device).unwrap();
    first.retain_resource(old.clone());
    first.finish(&mut earlier);
    drop(first);
    let mut later = device.create_command_encoder(&Default::default());
    let mut second = pool.begin(&device).unwrap();
    second.replay_pending(&mut later);
    second.retain_resource(new.clone());
    second.finish(&mut later);
    drop(second);
    drop(old);
    drop(new);
    queue.submit([later.finish()]);
    wait(&device);
    assert_eq!(budget.used_bytes(), 128, "完成标记尚未清理pending日志");
    drop(pool.begin(&device).unwrap());
    assert_eq!(
        budget.used_bytes(),
        64,
        "pending前缀已移除，但earlier宿主命令仍活着"
    );
    assert!(matches!(
        budget.reserve(65),
        Err(ResourceBudgetError::Capacity { .. })
    ));
    drop(budget.reserve(64).unwrap());
    drop(earlier);
    assert_eq!(budget.used_bytes(), 0, "最后宿主命令Drop后才能退款");
}
