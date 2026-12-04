//! 所有作者克隆共享同一名称目录。Oil 的函数索引跨源保留，必须先隔离。
use super::*;
use std::collections::HashSet;

pub(super) fn isolate(
    authors: &mut [naga::Module],
    consumer: &naga::Module,
    shared: &[TypeBind],
) -> Result<()> {
    let mut names = HashSet::new();
    for module in authors.iter().chain(std::iter::once(consumer)) {
        names.extend(
            module
                .functions
                .iter()
                .filter_map(|(_, value)| value.name.clone()),
        );
        names.extend(
            module
                .types
                .iter()
                .filter_map(|(_, value)| value.name.clone()),
        );
        names.extend(
            module
                .global_variables
                .iter()
                .filter_map(|(_, value)| value.name.clone()),
        );
        names.extend(
            module
                .constants
                .iter()
                .filter_map(|(_, value)| value.name.clone()),
        );
        names.extend(
            module
                .overrides
                .iter()
                .filter_map(|(_, value)| value.name.clone()),
        );
        names.extend(module.entry_points.iter().map(|entry| entry.name.clone()));
    }
    let isolate_constants = authors.len() > 1;
    let mut serial = 0u64;
    for (index, author) in authors.iter_mut().enumerate() {
        for (_, function) in author.functions.iter_mut() {
            function.name = Some(next_name("function", &mut serial, &mut names)?);
        }
        let shared_types = if index == 0 { shared } else { &[] };
        let protected = shared_types
            .iter()
            .map(|pair| pair.left)
            .chain(author.special_types.predeclared_types.values().copied())
            .collect::<HashSet<_>>();
        let handles = author
            .types
            .iter()
            .filter(|(handle, ty)| ty.name.is_some() && !protected.contains(handle))
            .map(|(handle, _)| handle)
            .collect::<Vec<_>>();
        for handle in handles {
            let mut ty = author.types[handle].clone();
            ty.name = Some(next_name("type", &mut serial, &mut names)?);
            author.types.replace(handle, ty);
        }
        if isolate_constants {
            for (_, constant) in author
                .constants
                .iter_mut()
                .filter(|(_, value)| value.name.is_some())
            {
                constant.name = Some(next_name("constant", &mut serial, &mut names)?);
            }
        }
    }
    Ok(())
}

fn next_name(kind: &str, serial: &mut u64, names: &mut HashSet<String>) -> Result<String> {
    loop {
        let name = format!("xsl_link_{kind}_{serial}_end");
        *serial = serial
            .checked_add(1)
            .ok_or_else(|| fail(Kind::Budget, "IR隔离名称编号溢出"))?;
        if names.insert(name.clone()) {
            return Ok(name);
        }
    }
}
