//! morph唯一差值目录、冷准入与codec；不修改旧48B顶点bank。
use super::*;
pub(super) mod accessors;
pub(super) mod codec;
mod geometry;
pub(super) use accessors::{collect, preflight, read_targets, weights_for_node};
pub use codec::{
    decode_model_morph_targets, encode_model_morph_targets, encoded_model_morph_targets_byte_len,
    plan_model_morph_targets, ModelMorphTargetsReadPlan,
};
pub(super) use geometry::{complete, Input};

/// 验证每通道同顶点目录、64目标与有限差值，不静默丢弃通道或目标。
pub fn validate_model_morph_targets(
    targets: &[ModelMorphTarget],
    vertices: usize,
) -> XorResult<()> {
    if targets.len() > MODEL_MORPH_TARGET_LIMIT {
        return Err(XorError::message("morph首用域最多64目标，不能截断成功"));
    }
    for target in targets {
        for values in [&target.positions, &target.normals, &target.tangents] {
            if !values.is_empty() && values.len() != vertices
                || values.iter().flatten().any(|v| !v.is_finite())
            {
                return Err(XorError::message("morph通道数量/有限值未配对"));
            }
        }
        if target.positions.is_empty() && target.normals.is_empty() && target.tangents.is_empty() {
            return Err(XorError::message("morph目标不能没有任何通道"));
        }
    }
    Ok(())
}

/// typed差值目录的逻辑容量；GPU48B对齐输出与工作副本需消费者另计。
pub fn model_morph_targets_working_bytes(targets: &[ModelMorphTarget]) -> XorResult<u64> {
    let mut bytes = (targets.len() as u64)
        .checked_mul(std::mem::size_of::<ModelMorphTarget>() as u64)
        .ok_or_else(source::budget_error)?;
    for t in targets {
        for values in [&t.positions, &t.normals, &t.tangents] {
            bytes = (values.len() as u64)
                .checked_mul(12)
                .and_then(|n| bytes.checked_add(n))
                .ok_or_else(source::budget_error)?;
        }
    }
    Ok(bytes)
}
