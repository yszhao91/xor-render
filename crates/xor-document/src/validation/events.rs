//! 账本事件身份与顺序合同；真实发生时间可以迟到，接收顺序不能倒退或覆盖历史。
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};
pub(crate) fn validate_events<'a>(
    lines: impl Iterator<Item = &'a str>,
    _header: &Value,
) -> Result<(), String> {
    static VALIDATOR: OnceLock<jsonschema::Validator> = OnceLock::new();
    let validator = VALIDATOR.get_or_init(|| {
        jsonschema::validator_for(
            &serde_json::from_str(include_str!("../../formats/event.json"))
                .expect("内置事件Schema有效"),
        )
        .expect("内置事件Schema可编译")
    });
    let mut ids = BTreeSet::new();
    let mut last_sequence = 0;
    for (index, line) in lines.enumerate() {
        let value: Value =
            serde_json::from_str(line).map_err(|e| format!("事件第{}行无效：{e}", index + 2))?;
        if let Some(error) = validator.iter_errors(&value).next() {
            return Err(format!("事件第{}行：{error}", index + 2));
        }
        let id = uuid::Uuid::parse_str(value["event_id"].as_str().unwrap_or_default())
            .map_err(|e| e.to_string())?;
        if id.is_nil() || ids.contains(&id) {
            return Err("事件身份无效或重复".into());
        }
        let sequence = value["sequence"].as_u64().ok_or("事件顺序无效")?;
        if sequence <= last_sequence {
            return Err("事件顺序必须严格递增".into());
        }
        if value["kind"] == "correction" {
            let previous = uuid::Uuid::parse_str(
                value["corrects_event_id"]
                    .as_str()
                    .ok_or("更正必须指定原事件")?,
            )
            .map_err(|e| e.to_string())?;
            if !ids.contains(&previous) {
                return Err("更正不能引用不存在的历史事件".into());
            }
        } else if !value["corrects_event_id"].is_null() {
            return Err("只有更正事件可以设置corrects_event_id".into());
        }
        ids.insert(id);
        last_sequence = sequence;
    }
    Ok(())
}
