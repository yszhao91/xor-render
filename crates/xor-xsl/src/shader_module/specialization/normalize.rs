//! 只做作者标量与Naga现有pipeline-constant合同间的边界投影。
use super::types::*;
use naga::{ScalarKind, TypeInner};
use std::collections::BTreeSet;

pub(super) fn constants(
    module: &naga::Module,
    values: &[ShaderModuleOverrideValue],
) -> Result<naga::back::PipelineConstants, String> {
    if values.len() > module.overrides.len() {
        return Err("override覆盖数量超过原声明；不能重复覆盖同一声明".into());
    }
    let mut resolved = BTreeSet::new();
    let mut constants = naga::back::PipelineConstants::default();
    for value in values {
        let (handle, declaration) = module
            .overrides
            .iter()
            .find(|(_, declaration)| match &value.selector {
                ShaderModuleOverrideSelector::Name(name) => declaration.name.as_ref() == Some(name),
                ShaderModuleOverrideSelector::Id(id) => declaration.id == Some(*id),
            })
            .ok_or_else(|| format!("未知override声明：{:?}", value.selector))?;
        if !resolved.insert(handle.index()) {
            return Err(format!("同一override声明被重复覆盖：{:?}", value.selector));
        }
        let TypeInner::Scalar(scalar) = module.types[declaration.ty].inner else {
            return Err("override声明必须是标量".into());
        };
        let number = match (scalar.kind, scalar.width, value.value) {
            (ScalarKind::Bool, _, ShaderModuleScalarValue::Bool(v)) => u8::from(v) as f64,
            (ScalarKind::Sint, 4, ShaderModuleScalarValue::I32(v)) => f64::from(v),
            (ScalarKind::Uint, 4, ShaderModuleScalarValue::U32(v)) => f64::from(v),
            (ScalarKind::Float, 2, ShaderModuleScalarValue::F16Bits(bits)) => {
                let half = half::f16::from_bits(bits);
                if !half.is_finite() {
                    return Err("override的f16覆盖必须是有限binary16位值".into());
                }
                // 所有有限binary16均可在原PipelineConstants的f64中精确表示。
                f64::from(half)
            }
            (ScalarKind::Float, 4, ShaderModuleScalarValue::F32(v)) if v.is_finite() => {
                f64::from(v)
            }
            (ScalarKind::Float, 4, ShaderModuleScalarValue::F32(_)) => {
                return Err("override的f32覆盖必须有限".into());
            }
            _ => {
                return Err(format!(
                    "override覆盖类型与原声明不符：{:?}",
                    value.selector
                ));
            }
        };
        let key = declaration
            .id
            .map(|id| id.to_string())
            .or_else(|| declaration.name.clone())
            .ok_or_else(|| "override声明缺少可选择的名称或ID".to_string())?;
        constants.insert(key, number);
    }
    Ok(constants)
}
