//! 原范围表达式由同Naga求值；辅助IR独立丢弃，不进入作者源、执行模块或程序身份。
use super::super::ShaderModuleLayoutWork;
use super::super::{constant_value, ir, naga_core};
use super::{LayoutError, budget, symbols, tokens::Token};
use std::{fmt::Write, ops::Range};
pub(super) struct Evaluated {
    pub values: Vec<u32>,
    pub usage: ShaderModuleLayoutWork,
}

pub(super) fn evaluate(
    source: &str,
    original: &naga::Module,
    tokens: &[Token],
    ranges: &[Range<usize>],
    capabilities: naga::valid::Capabilities,
) -> Result<Evaluated, LayoutError> {
    if ranges.is_empty() {
        return Ok(Evaluated {
            values: Vec::new(),
            usage: ShaderModuleLayoutWork::default(),
        });
    }
    let existing = symbols::names(source, original, tokens)?;
    let names = symbols::generated(&existing, ranges.len())?;
    let mut names_capacity_bytes = existing
        .capacity()
        .checked_mul(size_of::<&str>())
        .and_then(|n| n.checked_add(names.capacity().checked_mul(size_of::<String>())?))
        .ok_or("辅助名称容量溢出")?;
    for name in &names {
        names_capacity_bytes = names_capacity_bytes
            .checked_add(name.capacity())
            .ok_or("辅助名称容量溢出")?;
    }
    let bytes = required_bytes(source, ranges, &names)?;
    let mut auxiliary = String::new();
    auxiliary
        .try_reserve_exact(bytes)
        .map_err(|_| LayoutError::Budget("布局辅助源码分配失败".into()))?;
    auxiliary.push_str(source);
    for (range, name) in ranges.iter().zip(&names) {
        writeln!(
            auxiliary,
            "\nconst {name}:u32=u32(\n{}\n);",
            &source[range.clone()]
        )
        .map_err(|_| LayoutError::Budget("布局辅助源码生成失败".into()))?;
    }
    if auxiliary.len() != bytes {
        return Err("辅助源码精确长度与生成不一致".into());
    }
    let module = naga_core::parse(&auxiliary, capabilities).map_err(|e| {
        LayoutError::Unsupported(format!("Naga不能解析原布局属性辅助值：{}", e.message()))
    })?;
    let items = ir::ir_items(&module);
    if items > budget::auxiliary_ir(original)? {
        return Err(LayoutError::Budget(
            "布局辅助实际IR超过独立冷编译额度".into(),
        ));
    }
    // 辅助const已由同Naga Frontend归约；只取typed值。原主Module在真实布局归一后完整验证，
    // 不用辅助模块中尚未修复的Uniform布局提前否定合法作者。
    let (values, keys_capacity) = read_values(&module, &names)?;
    names_capacity_bytes = names_capacity_bytes
        .checked_add(keys_capacity)
        .ok_or("辅助身份容量溢出")?;
    let usage = ShaderModuleLayoutWork {
        source_bytes: bytes,
        source_capacity: auxiliary.capacity(),
        result_capacity_bytes: values
            .capacity()
            .checked_mul(size_of::<u32>())
            .ok_or("辅助值容量溢出")?,
        ir_items: items,
        probes: ranges.len(),
        names_capacity_bytes,
        ..Default::default()
    };
    Ok(Evaluated { values, usage })
}

fn required_bytes(
    source: &str,
    ranges: &[Range<usize>],
    names: &[String],
) -> Result<usize, LayoutError> {
    let mut sorted = Vec::new();
    sorted
        .try_reserve_exact(ranges.len())
        .map_err(|_| LayoutError::Budget("属性范围目录分配失败".into()))?;
    sorted.extend(ranges.iter());
    sorted.sort_unstable_by_key(|range| (range.start, range.end));
    if sorted.windows(2).any(|pair| pair[0].end > pair[1].start) {
        return Err("布局属性表达式范围重叠".into());
    }
    ranges
        .iter()
        .zip(names)
        .try_fold(source.len(), |total, (range, name)| {
            let expression = source.get(range.clone()).ok_or("布局范围无效或拆断UTF8")?;
            if expression.is_empty() {
                return Err("布局属性表达式范围为空".into());
            }
            // 完整辅助Source精确上界只来自原Source+互不重叠表达式+真实模板，不新增作者64KiB门。
            total
                .checked_add("\nconst :u32=u32(\n\n);\n".len())
                .and_then(|n| n.checked_add(name.len()))
                .and_then(|n| n.checked_add(expression.len()))
                .ok_or_else(|| LayoutError::Budget("布局辅助精确源码长度溢出".into()))
        })
}

fn read_values(module: &naga::Module, names: &[String]) -> Result<(Vec<u32>, usize), LayoutError> {
    let mut keys = Vec::new();
    keys.try_reserve_exact(names.len())
        .map_err(|_| LayoutError::Budget("辅助值身份目录分配失败".into()))?;
    keys.extend(names.iter().enumerate().map(|(i, name)| (name.as_str(), i)));
    keys.sort_unstable_by_key(|(name, _)| *name);
    let mut values = Vec::new();
    values
        .try_reserve_exact(names.len())
        .map_err(|_| LayoutError::Budget("辅助结果分配失败".into()))?;
    values.resize(names.len(), 0);
    let mut found = 0;
    for (_, constant) in module.constants.iter() {
        let Some(name) = constant.name.as_deref() else {
            continue;
        };
        let Ok(index) = keys.binary_search_by_key(&name, |(key, _)| *key) else {
            continue;
        };
        let naga::Literal::U32(value) =
            constant_value::literal(module, constant.init).map_err(LayoutError::Unsupported)?
        else {
            return Err("Naga原属性辅助值尚非typed u32".into());
        };
        values[keys[index].1] = value;
        found += 1;
    }
    if found != names.len() {
        return Err("Naga辅助const目录缺项".into());
    }
    let capacity = keys
        .capacity()
        .checked_mul(size_of::<(&str, usize)>())
        .ok_or("辅助身份容量溢出")?;
    Ok((values, capacity))
}
