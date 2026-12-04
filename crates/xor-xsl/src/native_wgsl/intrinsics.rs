//! 原材质十五槽的语义导入。类型桩没有GPU执行语义，链接必须全部消费。
use super::NativeWgslTextureOperation;
use crate::MaterialGraphTextureSlot as Slot;
use naga::{Handle, ScalarKind, TypeInner};
use std::collections::{BTreeMap, BTreeSet};
mod emission;
mod operation;
mod signature;
#[cfg(test)]
mod tests;
pub(super) use emission::{declaration_range, emitted, prune};
pub(crate) use operation::identify as operation;
pub(super) use operation::{source, symbol};
pub(super) use signature::{load_result, validate};

const SLOTS: [Slot; 15] = [
    Slot::BaseColor,
    Slot::Normal,
    Slot::MetallicRoughness,
    Slot::Occlusion,
    Slot::Emissive,
    Slot::ClearcoatFactor,
    Slot::ClearcoatRoughness,
    Slot::ClearcoatNormal,
    Slot::SpecularFactor,
    Slot::SpecularColor,
    Slot::Transmission,
    Slot::VolumeThickness,
    Slot::Anisotropy,
    Slot::SheenColor,
    Slot::SheenRoughness,
];

pub(super) struct Import {
    pub function: Handle<naga::Function>,
    pub slot: Slot,
    pub operation: NativeWgslTextureOperation,
    pub used_by_material: bool,
    pub default_uv: bool,
}

/// 同一个调用闭包同时决定绑定与源效应；未调用函数不会要求额外资源。
pub(super) fn identify(module: &naga::Module, material: Handle<naga::Function>) -> Vec<Import> {
    let mut slots = BTreeMap::new();
    for (handle, function) in module.functions.iter() {
        if let Some(identity) = function.name.as_deref().and_then(operation) {
            slots.insert(handle, identity);
        }
    }
    let visited = reachable(module, material);
    let mut defaults = BTreeSet::new();
    for handle in &visited {
        let function = &module.functions[*handle];
        super::control_flow::visit(&function.body, |statement| {
            if let naga::Statement::Call {
                function: target,
                arguments,
                ..
            } = statement
                && slots.get(target).is_some_and(|(_, operation)| {
                    let custom = match operation {
                        NativeWgslTextureOperation::SampleGrad => 4,
                        NativeWgslTextureOperation::SampleLod => 3,
                        _ => return false,
                    };
                    arguments
                        .get(custom)
                        .is_none_or(|a| !explicit(&function.expressions[*a], module))
                })
            {
                defaults.insert(*target);
            }
        });
    }
    slots
        .into_iter()
        .map(|(function, (slot, operation))| Import {
            function,
            slot,
            operation,
            used_by_material: visited.contains(&function),
            default_uv: defaults.contains(&function),
        })
        .collect()
}

/// 材质库只导出material；同一闭包用于资源声明、死函数删除与导入解析。
pub(super) fn reachable(
    module: &naga::Module,
    material: Handle<naga::Function>,
) -> BTreeSet<Handle<naga::Function>> {
    let mut pending = vec![material];
    let mut result = BTreeSet::new();
    while let Some(handle) = pending.pop() {
        if !result.insert(handle) {
            continue;
        }
        super::control_flow::visit(&module.functions[handle].body, |statement| {
            if let naga::Statement::Call { function, .. } = statement {
                pending.push(*function);
            }
        });
    }
    result
}

fn explicit(expression: &naga::Expression, module: &naga::Module) -> bool {
    match expression {
        naga::Expression::Literal(naga::Literal::U32(1)) => true,
        naga::Expression::Constant(c) => matches!(
            module.global_expressions[module.constants[*c].init],
            naga::Expression::Literal(naga::Literal::U32(1))
        ),
        _ => false,
    }
}
