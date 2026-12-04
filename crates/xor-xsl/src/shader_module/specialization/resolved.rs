//! Naga29保留已解override供后端读取；WGSL再发射前只投影已解数组尺寸并用原compactor退役声明。
use naga::{ArraySize, Module, TypeInner, proc::IndexableLength};
use std::num::NonZeroU32;

pub(super) fn finish(mut module: Module) -> Result<Module, String> {
    let pending = module
        .types
        .iter()
        .filter_map(|(handle, ty)| match ty.inner {
            TypeInner::Array {
                size: ArraySize::Pending(_),
                ..
            }
            | TypeInner::BindingArray {
                size: ArraySize::Pending(_),
                ..
            } => Some(handle),
            _ => None,
        })
        .collect::<Vec<_>>();
    for handle in pending {
        let mut ty = module.types[handle].clone();
        let size = match &mut ty.inner {
            TypeInner::Array { size, .. } | TypeInner::BindingArray { size, .. } => size,
            _ => return Err("已解数组投影丢失原类型身份".into()),
        };
        // 常量表达式、溢出及正数规则全部交原Naga Owner，不复制求值算法。
        let IndexableLength::Known(length) = size
            .resolve(module.to_ctx())
            .map_err(|error| format!("特化后数组尺寸不能解析：{error}"))?
        else {
            return Err("特化后Pending数组仍没有实际元素数".into());
        };
        *size = ArraySize::Constant(
            NonZeroU32::new(length).ok_or_else(|| "特化后数组元素数必须大于0".to_string())?,
        );
        super::super::type_projection::replace(&mut module, handle, ty, "xor_specialized_array")?;
    }
    naga::compact::compact(&mut module, naga::compact::KeepUnused::No);
    if !module.overrides.is_empty() {
        return Err("特化后仍存在可达override引用，不能伪装为已解析Module".into());
    }
    Ok(module)
}
