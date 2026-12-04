//! 稳定前缀只修改Naga符号身份；函数体和跨符号引用仍由原handle关联。
use super::*;
pub(in crate::native_wgsl) mod layout;

pub(super) fn emit(
    module: naga::Module,
    material: naga::Handle<naga::Function>,
    digest: [u8; 32],
    interface: &crate::MaterialParameterInterface,
) -> Result<NativeWgslEmission, String> {
    emit_root(module, material, digest, interface, true)
}

/// 遮罩与表面共用真实符号隔离/发射，只要求所选根自身的公开类型合同。
pub(super) fn emit_mask(
    module: naga::Module,
    root: naga::Handle<naga::Function>,
    digest: [u8; 32],
    interface: &crate::MaterialParameterInterface,
) -> Result<NativeWgslEmission, String> {
    emit_root(module, root, digest, interface, false)
}

fn emit_root(
    mut module: naga::Module,
    material: naga::Handle<naga::Function>,
    digest: [u8; 32],
    interface: &crate::MaterialParameterInterface,
    surface: bool,
) -> Result<NativeWgslEmission, String> {
    let semantic_imports = super::intrinsics::identify(&module, material);
    let parameter_imports = super::parameter_imports::identify(&module, material, interface);
    let mut import_names = std::collections::BTreeMap::new();
    use std::fmt::Write;
    let mut prefix = String::from("xsl_");
    for byte in digest {
        write!(prefix, "{byte:02x}").expect("写入String");
    }
    let mut exports = NativeWgslExports {
        material: String::new(),
        input: String::new(),
        parameters: String::new(),
        surface: String::new(),
        surface_fields: Default::default(),
        surface_connected: String::new(),
        input_uv_fields: Default::default(),
        parameter_descriptor_field: String::new(),
        texture_load_result: String::new(),
        texture_load_fields: Default::default(),
    };
    let types = module
        .types
        .iter()
        .map(|(h, t)| (h, t.clone()))
        .collect::<Vec<_>>();
    for (handle, mut ty) in types {
        let old = ty.name.as_deref().unwrap_or("anonymous");
        let name = format!("{prefix}_type_{}_{old}", handle.index());
        match old {
            "XorSurfaceInput" => exports.input = name.clone(),
            "XorMaterialParameters" => exports.parameters = name.clone(),
            "XorSurface" => exports.surface = name.clone(),
            "XorTextureLoad" => exports.texture_load_result = name.clone(),
            _ => (),
        }
        ty.name = Some(name);
        module.types.replace(handle, ty);
    }
    for (handle, function) in module.functions.iter_mut() {
        let mut name = format!(
            "{prefix}_fn_{}_{}",
            handle.index(),
            function.name.as_deref().unwrap_or("anonymous")
        );
        if handle == material {
            exports.material = name.clone();
        }
        if let Some(import) = semantic_imports.iter().find(|i| i.function == handle) {
            // Naga Namer会在尾数字后追加下划线；导入用固定ASCII终止词保留可核对身份。
            name = format!(
                "{prefix}_import_{}_slot_{}_function",
                handle.index(),
                import.slot.ordinal()
            );
            import_names.insert(handle, name.clone());
        }
        if let Some(import) = parameter_imports
            .iter()
            .find(|import| import.function == handle)
        {
            // 外名先编码，再加程序前缀；不以当前dense slot冒充稳定作者身份。
            name = format!(
                "{prefix}_{}",
                interface.declarations()[import.slot as usize].native_symbol()
            );
            import_names.insert(handle, name.clone());
        }
        function.name = Some(name);
    }
    for (h, global) in module.global_variables.iter_mut() {
        global.name = Some(format!("{prefix}_global_{}", h.index()));
    }
    for (h, constant) in module.constants.iter_mut() {
        constant.name = Some(format!("{prefix}_constant_{}", h.index()));
    }
    for (h, value) in module.overrides.iter_mut() {
        value.name = Some(format!("{prefix}_override_{}", h.index()));
    }
    let info = compiler::validate(&module).map_err(|e| {
        format!(
            "IR符号隔离后验证失败：{}",
            diagnostic::cause_chain(e.as_inner())
        )
    })?;
    let source = naga::back::wgsl::write_string(
        &module,
        &info,
        naga::back::wgsl::WriterFlags::EXPLICIT_TYPES,
    )
    .map_err(|e| format!("WGSL发射失败：{e}"))?;
    // writer可能有名字规则；重新解析实际产物并核实公开导出，不假定字符串拼接必然可链接。
    let emitted = compiler::parse(&source).map_err(|e| format!("发射产物解析失败：{e}"))?;
    let source = super::intrinsics::prune(source, &emitted, &exports.material)?;
    let emitted = compiler::parse(&source).map_err(|e| format!("调用闭包裁剪后解析失败：{e}"))?;
    compiler::validate(&emitted).map_err(|e| {
        format!(
            "发射产物语义验证失败：{}",
            diagnostic::cause_chain(e.as_inner())
        )
    })?;
    if !emitted
        .functions
        .iter()
        .any(|(_, f)| f.name.as_ref() == Some(&exports.material))
        || surface
            && [
                &exports.input,
                &exports.parameters,
                &exports.surface,
                &exports.texture_load_result,
            ]
            .into_iter()
            .any(|name| {
                !emitted
                    .types
                    .iter()
                    .any(|(_, t)| t.name.as_ref() == Some(name))
            })
    {
        return Err("WGSL writer改变了公开导出名称，不能发布未经核实的链接合同".into());
    }
    if surface {
        exports.input_uv_fields = layout::input_uv_fields(&emitted, &exports)?;
        (exports.surface_fields, exports.surface_connected) =
            layout::surface_fields(&emitted, &exports)?;
        exports.parameter_descriptor_field =
            super::parameter_imports::descriptor_field(&emitted, &exports)?;
        exports.texture_load_fields = layout::texture_load_fields(&emitted, &exports)?;
    }
    let imports = super::intrinsics::emitted(&source, &emitted, &semantic_imports, &import_names)?;
    let parameter_imports = super::parameter_imports::emitted(
        &source,
        &emitted,
        &parameter_imports,
        &import_names,
        interface,
    )?;
    Ok(NativeWgslEmission {
        source,
        exports,
        imports,
        parameter_imports,
    })
}
