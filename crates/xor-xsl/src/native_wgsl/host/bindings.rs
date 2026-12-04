//! 两向语义绑定在同一调用栈解析为真实函数handle，不能把token留待另一版程序解释。
use super::*;
use crate::native_wgsl::NativeWgslProgram;
use crate::shader_module::link::{FunctionBind, FunctionRef, Side, TypeBind};
use std::collections::BTreeSet;
pub(super) struct PreparedBindings {
    pub roots: Vec<FunctionRef>,
    pub functions: Vec<FunctionBind>,
    pub types: Vec<TypeBind>,
}
pub(super) fn resolve(
    program: &NativeWgslProgram,
    host: &naga::Module,
    bindings: &SurfaceHostBindings,
) -> Result<PreparedBindings> {
    let expected = host_interface(program)?.bindings;
    if expected.textures.len() != bindings.textures.len()
        || expected.parameters.len() != bindings.parameters.len()
    {
        return Err(fail(
            Kind::Reflection,
            "Host导入数量与同程序真实可达目录不一致",
        ));
    }
    super::super::abi::validate_layout(host).map_err(|e| fail(Kind::Reflection, e))?;
    let mut names = BTreeSet::new();
    let mut roots = vec![FunctionRef {
        side: Side::Left,
        handle: program.material,
    }];
    let mut functions = Vec::new();
    let mut add = |author, host_name: &str, reverse: bool| -> Result<()> {
        if !names.insert(host_name.to_owned()) {
            return Err(fail(Kind::Reflection, "Host函数被多个语义导入重复占用"));
        }
        let host = FunctionRef {
            side: Side::Right,
            handle: function(host, host_name)?,
        };
        let author = FunctionRef {
            side: Side::Left,
            handle: author,
        };
        roots.extend([author, host]);
        functions.push(if reverse {
            FunctionBind {
                import: host,
                implementation: author,
            }
        } else {
            FunctionBind {
                import: author,
                implementation: host,
            }
        });
        Ok(())
    };
    add(program.material, &bindings.material_bridge, true)?;
    let texture_imports = super::super::intrinsics::identify(&program._module, program.material);
    let mut texture_keys = BTreeSet::new();
    for binding in &bindings.textures {
        if !texture_keys.insert((binding.slot.ordinal(), binding.operation)) {
            return Err(fail(Kind::Reflection, "Host纹理语义绑定重复"));
        }
        let import = texture_imports
            .iter()
            .find(|i| {
                i.used_by_material && i.slot == binding.slot && i.operation == binding.operation
            })
            .ok_or_else(|| fail(Kind::Reflection, "Host纹理绑定不是本程序真实可达操作"))?;
        add(import.function, &binding.name, false)?;
    }
    let parameter_imports = super::super::parameter_imports::identify(
        &program._module,
        program.material,
        program.parameter_interface(),
    );
    let mut parameter_names = BTreeSet::new();
    for binding in &bindings.parameters {
        if !parameter_names.insert(binding.parameter_name.as_str()) {
            return Err(fail(Kind::Reflection, "Host参数外名绑定重复"));
        }
        let declaration = program
            .parameter_interface()
            .get(&binding.parameter_name)
            .ok_or_else(|| fail(Kind::Reflection, "Host参数外名不存在"))?;
        if declaration.value_type() != binding.value_type
            || program.parameter_interface().slot(&binding.parameter_name)
                != Some(binding.slot as usize)
        {
            return Err(fail(Kind::Reflection, "Host参数类型/规范槽与同目录不一致"));
        }
        let import = parameter_imports
            .iter()
            .find(|i| i.used_by_material && i.slot == binding.slot)
            .ok_or_else(|| fail(Kind::Reflection, "Host参数不是本程序可达导入"))?;
        add(import.function, &binding.name, false)?;
    }
    let types = [
        "XorSurfaceInput",
        "XorMaterialParameters",
        "XorSurface",
        "XorTextureLoad",
    ]
    .into_iter()
    .map(|name| {
        Ok(TypeBind {
            left: ty(&program._module, name)?,
            right: ty(host, name)?,
        })
    })
    .collect::<Result<_>>()?;
    Ok(PreparedBindings {
        roots,
        functions,
        types,
    })
}
fn function(module: &naga::Module, name: &str) -> Result<naga::Handle<naga::Function>> {
    let mut matches = module
        .functions
        .iter()
        .filter(|(_, f)| f.name.as_deref() == Some(name));
    let handle = matches
        .next()
        .map(|(h, _)| h)
        .ok_or_else(|| fail(Kind::Reflection, format!("可信Host函数{name}缺失")))?;
    if matches.next().is_some() {
        return Err(fail(Kind::Reflection, "可信Host函数身份不唯一"));
    }
    Ok(handle)
}
fn ty(module: &naga::Module, name: &str) -> Result<naga::Handle<naga::Type>> {
    let mut matches = module
        .types
        .iter()
        .filter(|(_, ty)| ty.name.as_deref() == Some(name));
    let handle = matches
        .next()
        .map(|(h, _)| h)
        .ok_or_else(|| fail(Kind::Reflection, format!("共享ABI{name}缺失")))?;
    if matches.next().is_some() {
        return Err(fail(Kind::Reflection, "共享ABI类型身份不唯一"));
    }
    Ok(handle)
}
