//! 只从实际发射后重解析的函数身份取声明范围，不能用正则切作者函数。
use super::Import;
use crate::native_wgsl::NativeWgslImportEmission;

pub(in crate::native_wgsl) fn emitted(
    source: &str,
    module: &naga::Module,
    original: &[Import],
    names: &std::collections::BTreeMap<naga::Handle<naga::Function>, String>,
) -> Result<Vec<NativeWgslImportEmission>, String> {
    let mut result = Vec::new();
    for import in original {
        if !import.used_by_material {
            continue;
        }
        let name = names.get(&import.function).ok_or("导入发射名称缺失")?;
        let range = declaration_range(source, module, name)?;
        result.push(NativeWgslImportEmission {
            slot: import.slot,
            operation: import.operation,
            name: name.clone(),
            range,
            used_by_material: import.used_by_material,
        });
    }
    result.sort_by_key(|i| i.range.start);
    if result
        .windows(2)
        .any(|pair| pair[0].range.end > pair[1].range.start)
    {
        return Err("导入函数声明范围交叠".into());
    }
    Ok(result)
}

/// Texture与命名参数共用同一实际IR函数范围核验，不能各自用文本搜索裁剪。
pub(in crate::native_wgsl) fn declaration_range(
    source: &str,
    module: &naga::Module,
    name: &str,
) -> Result<std::ops::Range<usize>, String> {
    let (handle, _) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some(name))
        .ok_or("发射后的导入函数身份丢失")?;
    let range = module
        .functions
        .get_span(handle)
        .to_range()
        .ok_or("导入函数缺少实际发射范围")?;
    let declaration = source
        .get(range.clone())
        .ok_or("导入声明范围超出发射源码")?;
    if !declaration.trim_start().starts_with("fn ")
        || !declaration.contains(name)
        || !declaration.trim_end().ends_with('}')
    {
        return Err("导入函数源范围不是完整声明".into());
    }
    Ok(range)
}

/// 删除不属于唯一导出material调用闭包的声明，避免未用helper要求无关宿主资源。
pub(in crate::native_wgsl) fn prune(
    mut source: String,
    module: &naga::Module,
    material: &str,
) -> Result<String, String> {
    let handle = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some(material))
        .map(|(h, _)| h)
        .ok_or("发射库缺少material导出")?;
    let kept = super::reachable(module, handle);
    let mut removed = Vec::new();
    for (handle, _) in module.functions.iter() {
        if !kept.contains(&handle) {
            let span = module
                .functions
                .get_span(handle)
                .to_range()
                .ok_or("不可达函数缺少声明范围")?;
            if source.get(span.clone()).is_none() {
                return Err("不可达函数范围越界".into());
            }
            removed.push(span);
        }
    }
    removed.sort_by_key(|r| r.start);
    if removed.windows(2).any(|p| p[0].end > p[1].start) {
        return Err("不可达函数声明范围交叠".into());
    }
    for range in removed.into_iter().rev() {
        source.replace_range(range, "");
    }
    Ok(source)
}
