//! 逻辑布局唯一checked对齐运算；领域消费者不另写一套公式。
use super::LayoutError;

pub(super) fn round_up(alignment: u64, value: u64) -> Result<u64, LayoutError> {
    if !alignment.is_power_of_two() {
        return Err(LayoutError::Invalid("逻辑布局对齐必须为非零2次幂".into()));
    }
    value
        .checked_add(alignment - 1)
        .map(|n| n & !(alignment - 1))
        .ok_or_else(|| LayoutError::Invalid("逻辑布局对齐溢出".into()))
}
