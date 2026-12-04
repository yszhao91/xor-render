//! 跨字段合同：身份、引用、图关系和业务账本不能仅靠JSON形状判断。
use crate::{NativeKind, validate_source};
use serde_json::Value;
use std::collections::BTreeSet;
mod events;
mod relations;
pub(crate) use events::validate_events;

pub(crate) fn validate_relations(kind: NativeKind, value: &Value) -> Result<(), String> {
    let id = value["document_id"].as_str().unwrap_or_default();
    let parsed = uuid::Uuid::parse_str(id).map_err(|e| format!("文档身份无效：{e}"))?;
    if parsed.is_nil() {
        return Err("文档身份不能为nil UUID".into());
    }
    let caps = value["required_capabilities"]
        .as_object()
        .ok_or("缺少能力声明")?;
    let version = if kind == NativeKind::Material {
        value["schema_version"].as_u64().unwrap_or(0)
    } else {
        1
    };
    if caps.len() != 1 || caps.get(kind.id()).and_then(Value::as_u64) != Some(version) {
        return Err("文档含当前作者不支持的必需能力；未进行有损写回".into());
    }
    let mut deps = BTreeSet::new();
    for dep in value["dependencies"].as_array().ok_or("缺少依赖目录")? {
        let key = dep["id"].as_str().unwrap_or_default();
        if !deps.insert(key) {
            return Err(format!("依赖身份重复：{key}"));
        }
        // 原CAD等作者拥有带命名空间/前缀的身份，不能强迫其改成新的UUID格式。
        let identity = dep["document_id"].as_str().unwrap_or_default();
        if identity == id || uuid::Uuid::parse_str(identity).is_ok_and(|v| v.is_nil()) {
            return Err("依赖不能为nil或引用自身文档".into());
        }
        if dep["revision_policy"] == "pinned" && !dep["revision"].is_u64() {
            return Err("固定修订依赖必须提供revision".into());
        }
    }
    relations::validate(kind, &value["payload"], &deps)
}

/// 原文本Writer提交前规范化修订；正文历史仍只由原文本缓冲拥有。
/// expected是原磁盘基线；身份/类型不可在普通保存中替换，旧事件记录不可删改。
pub fn prepare_source_save(
    kind: NativeKind,
    text: &str,
    expected: Option<&str>,
) -> Result<String, String> {
    let mut next = validate_source(kind, text)?;
    let Some(expected) = expected else {
        return Ok(text.into());
    };
    let old = validate_source(kind, expected)?;
    if next["document_id"] != old["document_id"] {
        return Err("普通保存不能替换文档身份；请显式新建文档".into());
    }
    if kind == NativeKind::Events && !event_body(text).starts_with(event_body(expected)) {
        return Err("业务账本只允许追加；更正应新增correction事件".into());
    }
    if text == expected {
        return Ok(text.into());
    }
    let revision = old["revision"]
        .as_u64()
        .ok_or("原修订无效")?
        .checked_add(1)
        .filter(|v| *v <= 9_007_199_254_740_991)
        .ok_or("文档修订耗尽")?;
    next["revision"] = revision.into();
    let mut normalized = if kind == NativeKind::Events {
        serde_json::to_string(&next)
    } else {
        serde_json::to_string_pretty(&next)
    }
    .map_err(|e| e.to_string())?
        + "\n";
    if kind == NativeKind::Events {
        normalized.push_str(event_body(text));
    }
    validate_source(kind, &normalized)?;
    Ok(normalized)
}

fn event_body(text: &str) -> &str {
    text.split_once('\n').map_or("", |(_, body)| body)
}
