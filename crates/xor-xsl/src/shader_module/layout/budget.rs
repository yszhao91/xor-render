//! 辅助冷编译使用独立额度，不缩小作者Source/IR合同，也不冒充RSS/驱动内存实测。
use super::super::{ir, limits};
use super::{LayoutError, capture::CaptureBudget};

pub(super) fn capture(source: &str, module: &naga::Module) -> Result<CaptureBudget, LayoutError> {
    let members = module.types.iter().try_fold(0usize, |total, (_, ty)| {
        let count = match &ty.inner {
            naga::TypeInner::Struct { members, .. } => members.len(),
            _ => 0,
        };
        total.checked_add(count).ok_or("布局成员目录长度溢出")
    })?;
    Ok(CaptureBudget {
        max_structs: module.types.len(),
        max_members: members,
        max_tokens: source.len(),
    })
}

pub(super) fn auxiliary_ir(module: &naga::Module) -> Result<usize, LayoutError> {
    ir::ir_items(module)
        .checked_add(limits::MAX_IR_ITEMS)
        .ok_or_else(|| LayoutError::Budget("布局辅助IR额度溢出".into()))
}
