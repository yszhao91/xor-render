//! 同逻辑DAG规范化真实IR的offset/span/stride；不改Naga bool标量宽度、不改Shader算法。
use super::{LayoutError, LayoutTable};

pub(crate) fn normalize(
    mut module: naga::Module,
    layouts: &LayoutTable,
) -> Result<naga::Module, LayoutError> {
    // 所有真实内存global都必须有明确布局资格；不能跳过未知Storage然后虚报已归一。
    for (_, global) in module.global_variables.iter() {
        if matches!(
            global.space,
            naga::AddressSpace::Storage { .. }
                | naga::AddressSpace::Uniform
                | naga::AddressSpace::WorkGroup
                | naga::AddressSpace::Private
        ) {
            let _ = layouts.get(global.ty)?;
        }
    }
    // 借用期先收有限handle目录，随后逐type同位置替换，不重建/重映射整套Naga句柄。
    let mut handles = Vec::new();
    handles
        .try_reserve_exact(module.types.len())
        .map_err(|_| LayoutError::Budget("布局类型投影目录分配失败".into()))?;
    handles.extend(module.types.iter().map(|(h, _)| h));
    for handle in handles {
        let layout = match layouts.get(handle) {
            Ok(Some(layout)) => layout,
            Ok(None) | Err(LayoutError::Unsupported(_)) => continue,
            Err(error) => return Err(error),
        };
        let mut ty = module.types[handle].clone();
        match &mut ty.inner {
            naga::TypeInner::Struct { members, span } => {
                for (member, offset) in members.iter_mut().zip(&layout.offsets) {
                    member.offset = u32::try_from(*offset)
                        .map_err(|_| LayoutError::Invalid("规范成员offset超出Naga表示".into()))?;
                }
                *span = u32::try_from(layout.minimum_size)
                    .map_err(|_| LayoutError::Invalid("规范struct span超出Naga表示".into()))?;
            }
            naga::TypeInner::Array { stride, .. } => {
                *stride = u32::try_from(layout.stride.ok_or("数组规范stride缺失")?)
                    .map_err(|_| LayoutError::Invalid("规范数组stride超出Naga表示".into()))?;
            }
            _ => continue,
        }
        super::super::type_projection::replace(&mut module, handle, ty, "xor_logical_layout")
            .map_err(LayoutError::Unsupported)?;
    }
    Ok(module)
}
