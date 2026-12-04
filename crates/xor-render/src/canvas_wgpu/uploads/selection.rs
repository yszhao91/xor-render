//! 实际分配与准入模拟共用尺寸策略；小帧不无条件占住已回收的大块。

/// 返回最小足够空闲块的索引；None沿原路径新建目标尺寸的合法暂存块。
/// 有额度时保留更大空闲块供后续大帧；额度紧张时仍整块复用，不能提前退费。
pub(super) fn choose_idle_chunk(
    capacities: impl Iterator<Item = u64>,
    requested: u64,
    reserved: u64,
    limit: u64,
) -> Option<usize> {
    let (index, capacity) = capacities
        .enumerate()
        .filter(|(_, capacity)| *capacity >= requested)
        .min_by_key(|(_, capacity)| *capacity)?;
    // 先验证减法域，避免reserved+requested溢出误判新增额度。
    let can_allocate = reserved <= limit && requested <= limit - reserved;
    if capacity > requested && can_allocate {
        None
    } else {
        Some(index)
    }
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
