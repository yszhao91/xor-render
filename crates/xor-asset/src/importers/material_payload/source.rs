//! 当前XMT唯一内容解码：Native材质4/schema12或同合同TOML；旧版本已淘汰。
use super::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use xor_document::NativeKind;

impl MaterialPayload {
    /// 后缀不参与内容分派；`.mat`只是`.xmt`读取别名，坏JSON不回退成TOML。
    pub fn from_source_str(source: &str) -> XorResult<Self> {
        Self::from_source_with_identities(source, None)
    }
    // 项目上下文由原导入边界提供；纯DTO解码不猜测项目根目录。
    pub(crate) fn from_source_with_identities(
        source: &str,
        identities: Option<&crate::AssetIdentityStore>,
    ) -> XorResult<Self> {
        if source.len() > 16 << 20 {
            return Err(XorError::message("材质源超过16MiB"));
        }
        if !source.trim_start().starts_with('{') {
            return Self::from_toml_str(source);
        }
        let doc = xor_document::validate_source(NativeKind::Material, source).map_err(|error| {
            XorError::message(format!(
                "XMT仅支持Native材质4 / xor-material/12；旧版本已淘汰：{error}"
            ))
        })?;
        let mut wire = doc["payload"].clone();
        wire["name"] = doc["name"].clone();
        let mut payload: Self = serde_json::from_value(wire)
            .map_err(|e| XorError::message(format!("XMT材质载荷无效：{e}")))?;
        check_dependencies(&doc, &payload, identities)?;
        payload.name = doc["name"].as_str().unwrap_or_default().into();
        payload.validate_author_program()?;
        payload.validate()?;
        Ok(payload)
    }

    /// 创建当前完整原生XMT；已有文档的身份/修订必须沿原文本Writer保存。
    pub fn to_source_string(
        &self,
        resolve_id: impl Fn(&str) -> crate::AssetId,
    ) -> XorResult<String> {
        self.validate_author_program()?;
        self.validate()?;
        let mut doc: Value = serde_json::from_str(
            &xor_document::create_source(NativeKind::Material, &self.name)
                .map_err(XorError::message)?,
        )
        .map_err(|e| XorError::message(e.to_string()))?;
        let mut payload =
            serde_json::to_value(self).map_err(|e| XorError::message(e.to_string()))?;
        payload
            .as_object_mut()
            .expect("MaterialPayload是对象")
            .remove("name");
        doc["payload"] = payload;
        doc["dependencies"] = self.author_dependencies()?.into_iter().enumerate().map(|(i,(uri,kind))| {
            json!({"id":format!("resource_{i}"),"document_id":format!("asset:{:016x}",resolve_id(uri).as_u64()),
                "uri":uri,"document_type":kind,"revision_policy":"latest"})
        }).collect();
        let text = serde_json::to_string_pretty(&doc)
            .map_err(|e| XorError::message(e.to_string()))?
            + "\n";
        // 写入前与读取完全同一合同，不发布缺字段或被截断的图/纹理声明。
        Self::from_source_str(&text)?;
        Ok(text)
    }
}

fn check_dependencies(
    doc: &Value,
    payload: &MaterialPayload,
    identities: Option<&crate::AssetIdentityStore>,
) -> XorResult<()> {
    let expected = payload.author_dependencies()?;
    let deps = doc["dependencies"].as_array().expect("文档Schema已校验");
    let actual = deps
        .iter()
        .map(|d| d["uri"].as_str().unwrap_or_default())
        .collect::<BTreeSet<_>>();
    if actual.len() != deps.len() || !actual.into_iter().eq(expected.keys().copied()) {
        return Err(XorError::message("XMT依赖目录与实际父材质/纹理不同"));
    }
    for dep in deps {
        let uri = dep["uri"].as_str().unwrap_or_default();
        if dep["document_type"] != expected[uri] {
            return Err(XorError::message("XMT依赖类型与实际材质/纹理/程序用途不同"));
        }
        let declared = dep["document_id"].as_str().unwrap_or_default();
        if let Some(hex) = declared.strip_prefix("asset:") {
            let id = u64::from_str_radix(hex, 16)
                .ok()
                .filter(|v| *v != 0 && hex.len() == 16)
                .ok_or_else(|| XorError::message("XMT资源身份声明无效"))?;
            if identities.is_some_and(|store| store.id_for(uri).as_u64() != id) {
                return Err(XorError::message("XMT依赖声明与项目稳定身份不一致"));
            }
        }
    }
    if deps.iter().any(|d| d["revision_policy"] != "latest") {
        return Err(XorError::message("当前材质导入器尚不支持固定修订依赖"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
