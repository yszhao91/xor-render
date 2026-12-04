//! 当前材质只接受Native材质4；旧版本已淘汰。
use serde_json::{Value, json};
pub(super) fn initialize(value: &mut Value) {
    value["schema_version"] = 4.into();
    value["required_capabilities"] = json!({"xor.material":4});
}
pub(super) fn extend_schema(schema: &mut Value) {
    schema["properties"]["schema_version"] = json!({"const":4});
    schema["properties"]["required_capabilities"]["additionalProperties"] = json!({"const":4});
    // 参数的单一定义在payload资料中，嵌入完整文档时提升到根，保持$ref唯一解释范围。
    if let Some(definitions) = schema["properties"]["payload"]
        .as_object_mut()
        .and_then(|payload| payload.remove("$defs"))
    {
        schema["$defs"] = definitions;
    }
}
