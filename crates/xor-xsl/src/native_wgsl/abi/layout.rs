//! 原始ABI在Naga解析后核对真实字段、类型和位置，不接受同名但布局漂移。
use naga::{Handle, Module, Type, TypeInner};

fn structure<'a>(
    module: &'a Module,
    name: &str,
    count: usize,
) -> Result<&'a [naga::StructMember], String> {
    let (_, ty) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some(name))
        .ok_or_else(|| format!("缺{name} ABI类型"))?;
    let TypeInner::Struct { members, .. } = &ty.inner else {
        return Err(format!("{name}不是ABI Struct"));
    };
    if members.len() != count {
        return Err(format!("{name} ABI字段数量不一致"));
    }
    Ok(members)
}
fn field(
    module: &Module,
    members: &[naga::StructMember],
    index: usize,
    name: &str,
    ty: crate::MaterialParameterType,
) -> Result<(), String> {
    let member = &members[index];
    if member.name.as_deref() != Some(name)
        || !super::super::parameter_imports::value_type(module, member.ty, ty)
    {
        return Err(format!("ABI字段{name}真实名称/类型/位置不一致"));
    }
    Ok(())
}
pub(in crate::native_wgsl) fn descriptor_type(module: &Module, ty: Handle<Type>) -> bool {
    matches!(
        module.types[ty].inner,
        TypeInner::Vector {
            size: naga::VectorSize::Quad,
            scalar: naga::Scalar {
                kind: naga::ScalarKind::Uint,
                width: 4
            }
        }
    )
}
pub(in crate::native_wgsl) fn validate_layout(module: &Module) -> Result<(), String> {
    let parameters = structure(module, "XorMaterialParameters", 11)?;
    let surface = structure(module, "XorSurface", 10)?;
    for descriptor in crate::material_fields() {
        if let Some(location) = descriptor.parameter {
            field(
                module,
                parameters,
                location.index,
                descriptor.name,
                location.value_type,
            )?;
        }
        if let Some(output) = descriptor.surface {
            field(
                module,
                surface,
                output.location.index,
                descriptor.name,
                output.location.value_type,
            )?;
        }
    }
    if parameters[7].name.as_deref() != Some("named_parameters")
        || !descriptor_type(module, parameters[7].ty)
    {
        return Err("ABI4 named descriptor必须保留在第8字段".into());
    }
    field(
        module,
        surface,
        9,
        "connected",
        crate::MaterialParameterType::U32,
    )
}
