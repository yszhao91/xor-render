//! 两个规范层的唯一同源解析装配；不访问磁盘、不裁剪核心校验。
use super::*;
pub(super) mod anisotropy;
mod common;
pub(super) mod sheen;
pub(super) fn validate_definition(m: &serde_json::Value, count: usize) -> XorResult<()> {
    anisotropy::validate_definition(m, count)?;
    sheen::validate_definition(m, count)
}
