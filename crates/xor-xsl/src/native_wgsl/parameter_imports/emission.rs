//! 参数导入复用同一声明范围核，向Renderer交付真实名字、typed身份和可达槽。
use super::*;

pub(in crate::native_wgsl) fn emitted(
    source: &str,
    module: &naga::Module,
    original: &[Import],
    names: &BTreeMap<Handle<naga::Function>, String>,
    interface: &Interface,
) -> Result<Vec<NativeWgslParameterImportEmission>, String> {
    let mut result = Vec::new();
    for import in original.iter().filter(|import| import.used_by_material) {
        let name = names.get(&import.function).ok_or("命名参数发射身份缺失")?;
        let range = super::super::intrinsics::declaration_range(source, module, name)?;
        let declaration = &interface.declarations()[import.slot as usize];
        result.push(NativeWgslParameterImportEmission {
            parameter_name: declaration.name().into(),
            slot: import.slot,
            value_type: declaration.value_type(),
            name: name.clone(),
            range,
            used_by_material: true,
        });
    }
    result.sort_by_key(|import| import.range.start);
    if result
        .windows(2)
        .any(|pair| pair[0].range.end > pair[1].range.start)
    {
        return Err("命名参数导入范围交叠".into());
    }
    Ok(result)
}

pub(in crate::native_wgsl) fn descriptor_field(
    module: &naga::Module,
    exports: &NativeWgslExports,
) -> Result<String, String> {
    let (_, function) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some(exports.material.as_str()))
        .ok_or("缺material发射导出")?;
    let parameter = function.arguments.get(1).ok_or("缺参数上下文")?;
    let ty = &module.types[parameter.ty];
    let TypeInner::Struct { members, .. } = &ty.inner else {
        return Err("参数上下文不是Struct".into());
    };
    if ty.name.as_ref() != Some(&exports.parameters)
        || members.len() != 11
        || !matches!(
            module.types[members[7].ty].inner,
            TypeInner::Vector {
                size: naga::VectorSize::Quad,
                scalar: naga::Scalar {
                    kind: Kind::Uint,
                    width: 4
                }
            }
        )
    {
        return Err("ABI4参数descriptor必须保留第8个vec4<u32>成员，总11字段".into());
    }
    members[7]
        .name
        .clone()
        .ok_or("发射参数descriptor缺真实字段名".into())
}
