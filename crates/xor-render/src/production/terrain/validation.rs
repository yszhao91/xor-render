//! checked真实逻辑与capacity先于分配；无业务状态突变。
use std::mem::size_of;
use xor_base::{XorError, XorResult};
pub(super) fn error(message: &str) -> XorError {
    XorError::message(message)
}
pub(super) fn reserve<T>(values: &mut Vec<T>, count: u64, limit: u64) -> XorResult<()> {
    let bytes = count
        .checked_mul(size_of::<T>() as u64)
        .ok_or_else(|| error("地形容量溢出"))?;
    if bytes > limit || count > u64::from(u32::MAX) {
        return Err(error("地形数据超过实际冷准备额度"));
    }
    let count = usize::try_from(count).map_err(|_| error("地形元素超过主机地址"))?;
    values
        .try_reserve_exact(count)
        .map_err(|_| error("地形cold分配失败"))?;
    if values.capacity() as u64 * size_of::<T>() as u64 > limit {
        return Err(error("地形实际capacity超过冷准备额度"));
    }
    Ok(())
}
pub(super) fn joint(bytes: impl IntoIterator<Item = u64>, limit: u64) -> XorResult<u64> {
    let total = bytes
        .into_iter()
        .try_fold(0_u64, |n, v| n.checked_add(v))
        .ok_or_else(|| error("地形联合工作容量溢出"))?;
    if total > limit {
        return Err(error("地形联合工作容量超过额度"));
    }
    Ok(total)
}
