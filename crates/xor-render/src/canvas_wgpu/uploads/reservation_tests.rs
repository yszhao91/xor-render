//! 使用生产预留算法验证共同预算；不依赖 GPU 模拟完成或创建占位 Buffer。

use super::{Reservation, required_with_tail};
use crate::canvas_wgpu::CanvasRenderError;

const BLOCK: u64 = 65536;

fn reservation<'a>(idle: &'a [u64], patch: &'a [u64]) -> Reservation<'a> {
    Reservation {
        required: 3 * BLOCK,
        current: 0,
        idle,
        idle_patch: patch,
        reserved: 0,
        limit: 3 * BLOCK,
        max_chunk: BLOCK,
    }
}

#[test]
fn reservation_accepts_exact_budget_and_rejects_without_mutation() {
    let idle = vec![BLOCK];
    let patch = vec![BLOCK];
    let mut plan = reservation(&idle, &patch);
    plan.reserved = 2 * BLOCK;
    assert!(plan.check().is_ok());
    plan.required += 4;
    assert!(matches!(
        plan.check(),
        Err(CanvasRenderError::UploadBudgetExceeded {
            reserved_bytes: 131072,
            max_bytes: 196608,
            ..
        })
    ));
    assert_eq!(idle, [BLOCK]);
    assert_eq!(patch, [BLOCK]);
    assert_eq!(plan.reserved, 2 * BLOCK);
}

#[test]
fn incomplete_frames_are_not_reclaimable_and_completed_chunks_are_reused() {
    let mut plan = reservation(&[], &[]);
    plan.reserved = 2 * BLOCK; // 两个尚未完成帧，均无空闲块。
    plan.required = 2 * BLOCK;
    assert!(plan.check().is_err());
    plan.required = BLOCK;
    assert!(plan.check().is_ok());
    let completed = [BLOCK, BLOCK];
    plan.idle = &completed;
    plan.required = 3 * BLOCK;
    assert!(plan.check().is_ok());
}

#[test]
fn reservation_preserves_current_writes_and_reclaims_only_idle_capacity() {
    let idle = [BLOCK];
    let patch = [BLOCK];
    let mut plan = reservation(&idle, &patch);
    plan.current = BLOCK;
    plan.reserved = 4 * BLOCK; // 当前块、在途块、空闲暂存、空闲补丁。
    plan.limit = 4 * BLOCK;
    assert!(plan.check().is_ok());
    plan.required = 4 * BLOCK;
    assert!(plan.check().is_err(), "当前帧和在途块不能当作可回收空闲");
}

#[test]
fn best_fit_and_rounding_do_not_double_count_idle_capacity() {
    let idle = [BLOCK, 2 * BLOCK];
    let mut plan = reservation(&idle, &[]);
    plan.max_chunk = 2 * BLOCK;
    plan.reserved = 3 * BLOCK;
    assert!(plan.check().is_ok());
    plan.required = 3 * BLOCK + 1;
    assert!(plan.check().is_err(), "最后一块最小64KiB不能超额入场");
    plan.limit = 4 * BLOCK;
    assert!(plan.check().is_ok());
}

#[test]
fn extreme_capacity_is_rejected_without_overflow_or_unbounded_simulation() {
    let mut plan = reservation(&[], &[]);
    plan.required = u64::MAX;
    plan.limit = u64::MAX;
    assert!(plan.check().is_err(), "对齐后的总容量溢出必须拒绝");
    plan.max_chunk = 0;
    assert!(plan.check().is_err());
}

#[test]
fn future_tail_is_reserved_without_overflow_or_changed_base_requirement() {
    let required = BLOCK;
    assert_eq!(
        required_with_tail(required, 2 * BLOCK, 0, 3 * BLOCK).unwrap(),
        3 * BLOCK
    );
    assert_eq!(
        required_with_tail(required, 0, 0, 3 * BLOCK).unwrap(),
        required
    );
    assert!(matches!(
        required_with_tail(required, u64::MAX, BLOCK, 3 * BLOCK),
        Err(CanvasRenderError::UploadBudgetExceeded {
            reserved_bytes: BLOCK,
            max_bytes: 196608,
            ..
        })
    ));
    assert_eq!(required, BLOCK, "尾部预留不能污染调用方已计划的上传量");
}

#[test]
fn small_large_small_host_frames_fit_without_consuming_the_large_idle_chunk() {
    use super::super::selection::choose_idle_chunk;

    let idle = [2 * BLOCK];
    let mut plan = reservation(&idle, &[]);
    plan.required = BLOCK;
    plan.reserved = 2 * BLOCK;
    plan.limit = 4 * BLOCK;
    plan.max_chunk = 16 * 1024 * 1024;
    assert!(plan.check().is_ok());
    assert_eq!(
        choose_idle_chunk(idle.into_iter(), BLOCK, plan.reserved, plan.limit),
        None
    );

    // 第一个宿主持64KiB，128KiB仍空闲；大帧复用后总额仍为192KiB。
    plan.required = 2 * BLOCK;
    plan.reserved = 3 * BLOCK;
    assert!(plan.check().is_ok());
    assert_eq!(
        choose_idle_chunk(idle.into_iter(), 2 * BLOCK, plan.reserved, plan.limit),
        Some(0)
    );
    plan.idle = &[];
    plan.required = BLOCK;
    assert!(plan.check().is_ok(), "第三个宿主64KiB恰在256KiB预算内");

    plan.reserved = 4 * BLOCK;
    assert!(matches!(
        plan.check(),
        Err(CanvasRenderError::UploadBudgetExceeded {
            reserved_bytes: 262144,
            max_bytes: 262144,
            ..
        })
    ));
    assert_eq!(idle, [2 * BLOCK]);
    assert_eq!(plan.reserved, 4 * BLOCK, "拒绝不能提前退宿主在用容量");
}

#[test]
fn larger_idle_chunk_remains_admissible_at_a_tight_budget() {
    let idle = [2 * BLOCK];
    let mut plan = reservation(&idle, &[]);
    plan.required = BLOCK;
    plan.reserved = 2 * BLOCK;
    plan.limit = 2 * BLOCK;
    plan.max_chunk = 16 * 1024 * 1024;
    assert!(plan.check().is_ok());
    plan.required = 2 * BLOCK + 1;
    assert!(plan.check().is_err());
    assert_eq!(idle, [2 * BLOCK]);
}
