//! 稳定名称对应typed参数导入，stub仅供语义检查；实例值必须由Host银行链接。
use super::{NativeWgslExports, NativeWgslParameterImportEmission};
use crate::{MaterialParameterInterface as Interface, MaterialParameterType as Type};
use naga::{Handle, ScalarKind as Kind, TypeInner};
use std::collections::BTreeMap;
mod emission;
pub(super) use emission::{descriptor_field, emitted};

pub(super) fn is_symbol(name: &str) -> bool {
    name.strip_prefix("xsl_parameter_")
        .and_then(|name| name.strip_suffix("_value"))
        .is_some_and(|hex| {
            !hex.is_empty()
                && hex.len() <= 128
                && hex.len().is_multiple_of(2)
                && hex
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
}
pub(super) fn source(interface: &Interface) -> String {
    interface
        .declarations()
        .iter()
        .map(|declaration| {
            let ty = declaration.value_type();
            let zero = match ty {
                Type::Bool => "false".to_owned(),
                Type::I32 => "0i".into(),
                Type::U32 => "0u".into(),
                _ => format!("{}(0.0)", ty.wgsl_type_name()),
            };
            format!(
                "\nfn {}(parameters:XorMaterialParameters)->{}{{return {zero};}}\n",
                declaration.native_symbol(),
                ty.wgsl_type_name()
            )
        })
        .collect()
}
pub(super) fn value_type(module: &naga::Module, handle: Handle<naga::Type>, ty: Type) -> bool {
    match (&module.types[handle].inner, ty) {
        (TypeInner::Scalar(s), Type::Bool) => s.kind == Kind::Bool,
        (TypeInner::Scalar(s), Type::I32) => s.kind == Kind::Sint && s.width == 4,
        (TypeInner::Scalar(s), Type::U32) => s.kind == Kind::Uint && s.width == 4,
        (TypeInner::Scalar(s), Type::F32) => s.kind == Kind::Float && s.width == 4,
        (TypeInner::Vector { size, scalar }, Type::Vec2 | Type::Vec3 | Type::Vec4) => {
            *size as usize == ty.components() && scalar.kind == Kind::Float && scalar.width == 4
        }
        _ => false,
    }
}
pub(super) fn validate(
    module: &naga::Module,
    author_bytes: usize,
    interface: &Interface,
) -> Result<(), String> {
    for (handle, function) in module.functions.iter() {
        if function
            .name
            .as_deref()
            .is_some_and(|name| name.starts_with("xsl_parameter_"))
            && module
                .functions
                .get_span(handle)
                .to_range()
                .is_none_or(|range| range.start <= author_bytes)
        {
            return Err("命名参数导入不能由作者提供实现".into());
        }
    }
    for declaration in interface.declarations() {
        let symbol = declaration.native_symbol();
        let (_, function) = module
            .functions
            .iter()
            .find(|(_, f)| f.name.as_deref() == Some(symbol.as_str()))
            .ok_or("缺命名参数语义导入")?;
        if function.arguments.len() != 1
            || module.types[function.arguments[0].ty].name.as_deref()
                != Some("XorMaterialParameters")
            || function.arguments[0].binding.is_some()
            || function.result.as_ref().is_none_or(|result| {
                result.binding.is_some() || !value_type(module, result.ty, declaration.value_type())
            })
        {
            return Err(format!(
                "命名参数{}导入签名与typed接口不一致",
                declaration.name()
            ));
        }
    }
    Ok(())
}
pub(super) struct Import {
    pub function: Handle<naga::Function>,
    pub slot: u32,
    pub used_by_material: bool,
}
pub(super) fn identify(
    module: &naga::Module,
    material: Handle<naga::Function>,
    interface: &Interface,
) -> Vec<Import> {
    let symbols = interface
        .declarations()
        .iter()
        .enumerate()
        .map(|(slot, declaration)| (declaration.native_symbol(), slot as u32))
        .collect::<BTreeMap<_, _>>();
    let reached = super::intrinsics::reachable(module, material);
    module
        .functions
        .iter()
        .filter_map(|(function, body)| {
            symbols.get(body.name.as_deref()?).map(|slot| Import {
                function,
                slot: *slot,
                used_by_material: reached.contains(&function),
            })
        })
        .collect()
}
