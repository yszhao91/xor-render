//! 发射后的函数值布局按真实IR与共同字段目录交叉核验。
use super::*;
/// 输出名、实际类型和connected成员取自发射IR，不能在Renderer猜原名字。
pub(in crate::native_wgsl) fn surface_fields(
    module: &naga::Module,
    exports: &NativeWgslExports,
) -> Result<([String; 9], String), String> {
    let (_, ty) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_ref() == Some(&exports.surface))
        .ok_or("有效Surface发射身份丢失")?;
    let naga::TypeInner::Struct { members, .. } = &ty.inner else {
        return Err("Surface发射类型不是Struct".into());
    };
    if members.len() != 10 {
        return Err("ABI4 Surface必须为九有效值与connected".into());
    }
    let mut names = Vec::new();
    for field in crate::MaterialSurfaceField::ALL {
        let location = field.descriptor().surface.unwrap().location;
        let member = &members[location.index];
        if !parameter_imports::value_type(module, member.ty, location.value_type) {
            return Err("Surface实际输出类型与目录不一致".into());
        }
        names.push(member.name.clone().ok_or("Surface实际输出缺少成员名")?);
    }
    if !parameter_imports::value_type(module, members[9].ty, crate::MaterialParameterType::U32) {
        return Err("Surface connected实际类型必须是u32".into());
    }
    Ok((
        names.try_into().map_err(|_| "Surface目录数量不完整")?,
        members[9].name.clone().ok_or("connected缺少实际成员名")?,
    ))
}
/// 结果类型按实际IR核验，发射后的字段名随同公开类型身份一起交付。
pub(in crate::native_wgsl) fn texture_load_fields(
    module: &naga::Module,
    exports: &NativeWgslExports,
) -> Result<[String; 2], String> {
    let (handle, ty) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_ref() == Some(&exports.texture_load_result))
        .ok_or("CheckedLoad结果类型发射身份丢失")?;
    if !intrinsics::load_result(module, handle) {
        return Err("CheckedLoad结果实际类型不匹配".into());
    }
    let naga::TypeInner::Struct { members, .. } = &ty.inner else {
        unreachable!("同一类型核已验证");
    };
    let fields = members
        .iter()
        .map(|member| {
            member
                .name
                .clone()
                .ok_or("CheckedLoad结果缺少真实字段名".into())
        })
        .collect::<Result<Vec<_>, String>>()?;
    fields
        .try_into()
        .map_err(|_| "CheckedLoad结果字段数不匹配".into())
}

/// 原ABI固定字段顺序与最终IR类型身份连接；不在作者文本中搜索或猜测writer的命名规则。
pub(in crate::native_wgsl) fn input_uv_fields(
    module: &naga::Module,
    exports: &NativeWgslExports,
) -> Result<[String; 6], String> {
    let function = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_ref() == Some(&exports.material))
        .map(|(_, f)| f)
        .ok_or("发射后material导出缺失")?;
    let ty = &module.types[function
        .arguments
        .first()
        .ok_or("发射后material缺少输入参数")?
        .ty];
    let naga::TypeInner::Struct { members, .. } = &ty.inner else {
        return Err("发射后输入不是Struct".into());
    };
    if ty.name.as_ref() != Some(&exports.input) || members.len() != 18 {
        return Err("发射后输入Struct身份或字段数量改变".into());
    }
    let mut names = std::collections::BTreeSet::new();
    let mut result = Vec::new();
    for member in &members[..6] {
        if !matches!(
            module.types[member.ty].inner,
            naga::TypeInner::Vector {
                size: naga::VectorSize::Bi,
                scalar: naga::Scalar {
                    kind: naga::ScalarKind::Float,
                    width: 4
                },
            }
        ) {
            return Err("发射后UV/梯度字段不满足原ABI vec2<f32>".into());
        }
        let name = member.name.clone().ok_or("发射后UV/梯度字段缺少名称")?;
        if !names.insert(name.clone()) {
            return Err("发射后UV/梯度字段名称重复".into());
        }
        result.push(name);
    }
    result
        .try_into()
        .map_err(|_| "发射后UV/梯度字段目录不完整".into())
}
