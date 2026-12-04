//! Schema定义真实payload边界；每类型编译一次校验器，不加载世界或执行任何定义。
use crate::{NativeKind, validation};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};
mod definitions;
mod material;

fn definition(kind: NativeKind) -> Result<&'static Value, String> {
    static DEFINITIONS: OnceLock<BTreeMap<NativeKind, Value>> = OnceLock::new();
    DEFINITIONS
        .get_or_init(definitions::load)
        .get(&kind)
        .ok_or_else(|| format!("{}由原作者创建，不能使用结构化源模板", kind.id()))
}
/// 返回供Monaco/工具客户端使用的完整离线Schema，不含远程引用。
pub fn source_schema(kind: NativeKind) -> Result<Value, String> {
    let mut schema: Value =
        serde_json::from_str(include_str!("../formats/common.json")).expect("内置共同Schema有效");
    schema["properties"]["document_type"] = json!({"const":kind.id()});
    schema["properties"]["payload"] = definition(kind)?["schema"].clone();
    schema["properties"]["format"] = json!({"const":if kind == NativeKind::Events {
        "xor-event-journal" } else { "xor-document" }});
    if kind == NativeKind::Material {
        material::extend_schema(&mut schema);
    }
    Ok(schema)
}
/// 创建有效且独立的身份；事件文件只有流头时表示合法空账本。
pub fn create_source(kind: NativeKind, name: &str) -> Result<String, String> {
    let mut value = json!({"format":if kind == NativeKind::Events {"xor-event-journal"} else {"xor-document"},
        "container_version":1,"document_type":kind,"schema_version":1,
        "document_id":uuid::Uuid::new_v4(),"revision":0,"name":name,
        "required_capabilities":{kind.id():1},"dependencies":[],
        "payload":definition(kind)?["template"]});
    if kind == NativeKind::Material {
        material::initialize(&mut value);
    }
    if kind == NativeKind::Events {
        value["payload"]["stream_name"] = name.into();
    }
    let text = if kind == NativeKind::Events {
        serde_json::to_string(&value)
    } else {
        serde_json::to_string_pretty(&value)
    }
    .map_err(|e| e.to_string())?
        + "\n";
    validate_source(kind, &text)?;
    Ok(text)
}
/// 打开与提交都走同一合同；内容错误不能降级成任意可写JSON。
pub fn validate_source(kind: NativeKind, text: &str) -> Result<Value, String> {
    if text.len() > 2 * 1024 * 1024 {
        return Err("原生源超过2MiB编辑额度".into());
    }
    if kind == NativeKind::Events && !text.ends_with('\n') {
        return Err("事件账本必须以完整换行记录结束".into());
    }
    let mut lines = text.lines();
    let header = if kind == NativeKind::Events {
        lines.next().ok_or("事件账本缺少流头")?
    } else {
        text
    };
    let value: Value =
        serde_json::from_str(header).map_err(|e| format!("原生文档JSON无效：{e}"))?;
    static VALIDATORS: OnceLock<BTreeMap<NativeKind, OnceLock<jsonschema::Validator>>> =
        OnceLock::new();
    let slot = VALIDATORS
        .get_or_init(|| {
            NativeKind::ALL
                .iter()
                .filter(|k| k.is_source())
                .map(|k| (*k, OnceLock::new()))
                .collect()
        })
        .get(&kind)
        .ok_or("该类型由原作者校验")?;
    let validator = slot.get_or_init(|| {
        jsonschema::validator_for(&source_schema(kind).expect("源类型已登记"))
            .expect("内置Schema必须可编译")
    });
    if let Some(error) = validator.iter_errors(&value).next() {
        return Err(format!("{} {}：{error}", kind.id(), error.instance_path()));
    }
    validation::validate_relations(kind, &value)?;
    if kind == NativeKind::Events {
        validation::validate_events(lines, &value)?;
    }
    Ok(value)
}
