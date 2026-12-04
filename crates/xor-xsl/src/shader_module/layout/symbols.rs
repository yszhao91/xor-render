//! 一次借用名称目录，覆盖被IR消解的alias；不反复扫描源码或让注释改变辅助命名。
use super::{LayoutError, tokens::Token};

pub(super) fn names<'a>(
    source: &'a str,
    module: &'a naga::Module,
    tokens: &[Token],
) -> Result<Vec<&'a str>, LayoutError> {
    let extra = module
        .types
        .len()
        .checked_add(module.constants.len())
        .and_then(|n| n.checked_add(module.overrides.len()))
        .and_then(|n| n.checked_add(module.global_variables.len()))
        .and_then(|n| n.checked_add(module.functions.len()))
        .and_then(|n| n.checked_add(module.entry_points.len()))
        .ok_or("辅助名称目录溢出")?;
    let mut names = Vec::new();
    names
        .try_reserve_exact(tokens.len().checked_add(extra).ok_or("辅助名称容量溢出")?)
        .map_err(|_| LayoutError::Budget("辅助名称目录分配失败".into()))?;
    // 已验证源码的token保所有标识符（包括alias及局部名）；标点/数字额外进入目录无语义影响。
    names.extend(tokens.iter().map(|token| token.text(source)));
    names.extend(
        module
            .types
            .iter()
            .filter_map(|(_, value)| value.name.as_deref()),
    );
    names.extend(
        module
            .constants
            .iter()
            .filter_map(|(_, value)| value.name.as_deref()),
    );
    names.extend(
        module
            .overrides
            .iter()
            .filter_map(|(_, value)| value.name.as_deref()),
    );
    names.extend(
        module
            .global_variables
            .iter()
            .filter_map(|(_, value)| value.name.as_deref()),
    );
    names.extend(
        module
            .functions
            .iter()
            .filter_map(|(_, value)| value.name.as_deref()),
    );
    names.extend(module.entry_points.iter().map(|entry| entry.name.as_str()));
    names.sort_unstable();
    names.dedup();
    Ok(names)
}

pub(super) fn generated(existing: &[&str], count: usize) -> Result<Vec<String>, LayoutError> {
    let mut result = Vec::new();
    result
        .try_reserve_exact(count)
        .map_err(|_| LayoutError::Budget("辅助const名称分配失败".into()))?;
    let mut ordinal = 0usize;
    while result.len() < count {
        let candidate = format!("xor_layout_probe_{ordinal}");
        ordinal = ordinal.checked_add(1).ok_or("辅助const名称计数溢出")?;
        if existing.binary_search(&candidate.as_str()).is_err() {
            result.push(candidate);
        }
    }
    Ok(result)
}
