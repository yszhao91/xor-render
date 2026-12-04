//! 生产纯选择器合同；只观察合法空闲容量，不伪造GPU完成或释放宿主owner。

use super::choose_idle_chunk;

const BLOCK: u64 = 65536;

#[test]
fn small_frame_preserves_a_larger_idle_chunk_when_budget_allows() {
    let idle = [2 * BLOCK];
    assert_eq!(
        choose_idle_chunk(idle.into_iter(), BLOCK, 2 * BLOCK, 4 * BLOCK),
        None
    );
    assert_eq!(idle, [2 * BLOCK], "纯决策不能驱逐后续大帧可用块");
}

#[test]
fn tight_budget_reuses_a_larger_idle_chunk_instead_of_rejecting() {
    assert_eq!(
        choose_idle_chunk([2 * BLOCK].into_iter(), BLOCK, 2 * BLOCK, 2 * BLOCK),
        Some(0)
    );
    assert_eq!(
        choose_idle_chunk([2 * BLOCK].into_iter(), BLOCK, 2 * BLOCK, 3 * BLOCK - 1),
        Some(0)
    );
}

#[test]
fn exact_capacity_is_reused_even_with_room_for_another_allocation() {
    assert_eq!(
        choose_idle_chunk([2 * BLOCK, BLOCK].into_iter(), BLOCK, 3 * BLOCK, 8 * BLOCK),
        Some(1)
    );
}

#[test]
fn tight_budget_chooses_the_smallest_sufficient_candidate() {
    assert_eq!(
        choose_idle_chunk(
            [3 * BLOCK, BLOCK, 2 * BLOCK].into_iter(),
            BLOCK + 4,
            6 * BLOCK,
            6 * BLOCK,
        ),
        Some(2)
    );
    assert_eq!(
        choose_idle_chunk([BLOCK].into_iter(), 2 * BLOCK, BLOCK, 2 * BLOCK),
        None
    );
}

#[test]
fn adding_exact_remaining_capacity_is_allowed_without_unsigned_overflow() {
    assert_eq!(
        choose_idle_chunk([u64::MAX].into_iter(), u64::MAX - 1, 0, u64::MAX),
        None
    );
    assert_eq!(
        choose_idle_chunk([u64::MAX].into_iter(), 4, u64::MAX - 3, u64::MAX),
        Some(0)
    );
    assert_eq!(
        choose_idle_chunk([8].into_iter(), 4, u64::MAX, u64::MAX - 1),
        Some(0),
        "既有总额超配额时只能复用，不能下溢获得假新增额度"
    );
}
