//! 只对可信Naga writer产物恢复作者入口名，随后仍由共同核完整重解析验证。

pub(in crate::shader_module) fn emit(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    author_entry: &str,
    target: super::super::ShaderModuleTarget,
) -> Result<String, String> {
    emit_entries(module, info, &[author_entry], target)
}

pub(in crate::shader_module) fn emit_entries(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    author_entries: &[&str],
    target: super::super::ShaderModuleTarget,
) -> Result<String, String> {
    // WGSL预声明匿名结果依赖真实类型推断；EXPLICIT_TYPES会写出未声明的Naga内部名。
    // 保官方writer正常推断路径，产物仍须立即重解析并沿共同核完整验证。
    let mut source =
        naga::back::wgsl::write_string(module, info, naga::back::wgsl::WriterFlags::empty())
            .map_err(|error| format!("Naga特化WGSL发射失败：{error}"))?;
    let mut parsed = super::super::naga_core::parse(&source, target.capabilities())
        .map_err(|error| format!("Naga发射的WGSL不能重解析：{}", error.message()))?;
    if author_entries
        .iter()
        .any(|entry| namespace_collision(&parsed, entry))
    {
        // Writer可能把合法的main7辅助函数改成main7_，占用作者入口main7_。
        // 只在真实冲突时按原IR句柄改内部名字，调用/类型引用仍由同一Naga writer负责。
        let mut renamed = module.clone();
        internal_namespace(&mut renamed, author_entries);
        source =
            naga::back::wgsl::write_string(&renamed, info, naga::back::wgsl::WriterFlags::empty())
                .map_err(|error| format!("Naga特化WGSL发射失败：{error}"))?;
        parsed = super::super::naga_core::parse(&source, target.capabilities())
            .map_err(|error| format!("Naga发射的WGSL不能重解析：{}", error.message()))?;
        if author_entries
            .iter()
            .any(|entry| namespace_collision(&parsed, entry))
        {
            return Err("Naga内部生成声明仍占用作者入口名，不能错误绑定入口".into());
        }
    }
    if parsed.entry_points.len() != author_entries.len()
        || !parsed
            .entry_points
            .iter()
            .zip(&module.entry_points)
            .all(|(generated, original)| generated.stage == original.stage)
    {
        return Err("发射WGSL的真实阶段入口目录改变".into());
    }
    let mut edits = Vec::new();
    for (entry, &author) in parsed.entry_points.iter().zip(author_entries) {
        if entry.name == author {
            continue;
        }
        // Writer 按处理后的真实 IR 入口顺序写出。入口不能作为普通函数被调用。
        let declaration = format!("fn {}(", entry.name);
        let mut locations = source.match_indices(&declaration);
        let Some((start, _)) = locations.next() else {
            return Err("发射WGSL中未找到真实入口声明".into());
        };
        if locations.next().is_some() {
            return Err("发射WGSL入口声明不唯一，不能安全恢复作者名".into());
        }
        edits.push((start..start + declaration.len(), format!("fn {author}(")));
    }
    edits.sort_unstable_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, replacement) in edits {
        source.replace_range(range, &replacement);
    }
    Ok(source)
}

fn namespace_collision(module: &naga::Module, entry: &str) -> bool {
    module
        .functions
        .iter()
        .any(|(_, f)| f.name.as_deref() == Some(entry))
        || module
            .global_variables
            .iter()
            .any(|(_, v)| v.name.as_deref() == Some(entry))
        || module
            .constants
            .iter()
            .any(|(_, c)| c.name.as_deref() == Some(entry))
        || module
            .types
            .iter()
            .any(|(_, t)| t.name.as_deref() == Some(entry))
}

fn internal_namespace(module: &mut naga::Module, entries: &[&str]) {
    let mut prefix = "xor_specialized".to_string();
    // UniqueArena::replace要求新类型尚不存在；避开全部原类型前缀再稳定改名。
    while entries.iter().any(|entry| entry.starts_with(&prefix))
        || module.types.iter().any(|(_, ty)| {
            ty.name
                .as_deref()
                .is_some_and(|name| name.starts_with(&prefix))
        })
    {
        prefix.push('x');
    }
    let types = module
        .types
        .iter()
        .map(|(handle, _)| handle)
        .collect::<Vec<_>>();
    for handle in types {
        let mut ty = module.types[handle].clone();
        ty.name = Some(format!("{prefix}_type_{}", handle.index()));
        module.types.replace(handle, ty);
    }
    for (handle, function) in module.functions.iter_mut() {
        function.name = Some(format!("{prefix}_function_{}", handle.index()));
    }
    for (handle, global) in module.global_variables.iter_mut() {
        global.name = Some(format!("{prefix}_global_{}", handle.index()));
    }
    for (handle, constant) in module.constants.iter_mut() {
        constant.name = Some(format!("{prefix}_constant_{}", handle.index()));
    }
}
