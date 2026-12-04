//! 真实WGSL内建结果类型及inferred局部发射，不包装成作者命名结构或执行类型探针。
mod locals;
mod types;
pub(super) use types::BuiltinResult;
