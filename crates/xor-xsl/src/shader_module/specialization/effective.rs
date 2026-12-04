//! 仅投影Naga已完成求值的override结果；不解释常量运算，也不依赖WGSL writer或IR serde。
use super::super::constant_value::literal;
use naga::{Literal, Module};
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Id(u16),
    Name(String),
}

pub(super) fn encode(module: &Module) -> Result<Vec<u8>, String> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(module.overrides.len())
        .map_err(|_| "有效override目录分配失败")?;
    for (_, declaration) in module.overrides.iter() {
        let key = match (declaration.id, declaration.name.as_ref()) {
            (Some(id), _) => Key::Id(id),
            (None, Some(name)) => Key::Name(name.clone()),
            // 工作组/数组表达式的内部匿名override只由真实作者常量导出，不是独立输入。
            (None, None) => continue,
        };
        let init = declaration.init.ok_or("Naga特化结果仍缺override有效值")?;
        rows.push((key, literal(module, init)?));
    }
    rows.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let capacity = rows
        .iter()
        .try_fold(4usize, |bytes, (key, _)| {
            let key_bytes = match key {
                Key::Id(_) => 3,
                Key::Name(n) => 5usize.checked_add(n.len())?,
            };
            bytes.checked_add(key_bytes)?.checked_add(9)
        })
        .ok_or("有效override身份长度溢出")?;
    let mut encoded = Vec::new();
    encoded
        .try_reserve_exact(capacity)
        .map_err(|_| "有效override身份分配失败")?;
    let count = u32::try_from(rows.len()).map_err(|_| "有效override数量超出固定编码")?;
    encoded.extend_from_slice(&count.to_le_bytes());
    for (key, value) in rows {
        match key {
            Key::Id(id) => {
                encoded.push(0);
                encoded.extend_from_slice(&id.to_le_bytes());
            }
            Key::Name(name) => {
                encoded.push(1);
                let len = u32::try_from(name.len()).map_err(|_| "override名称超过固定编码")?;
                encoded.extend_from_slice(&len.to_le_bytes());
                encoded.extend_from_slice(name.as_bytes());
            }
        }
        encode_literal(&mut encoded, value);
    }
    Ok(encoded)
}

fn encode_literal(output: &mut Vec<u8>, value: Literal) {
    macro_rules! bits {
        ($tag:expr,$value:expr) => {{
            output.push($tag);
            output.extend_from_slice(&($value).to_le_bytes());
        }};
    }
    match value {
        Literal::Bool(v) => output.extend_from_slice(&[1, u8::from(v)]),
        Literal::I32(v) => bits!(2, v),
        Literal::U32(v) => bits!(3, v),
        Literal::F32(v) => bits!(4, v.to_bits()),
        Literal::F16(v) => bits!(5, v.to_bits()),
        Literal::I64(v) => bits!(6, v),
        Literal::U64(v) => bits!(7, v),
        Literal::F64(v) => bits!(8, v.to_bits()),
        Literal::AbstractInt(v) => bits!(9, v),
        Literal::AbstractFloat(v) => bits!(10, v.to_bits()),
    }
}
