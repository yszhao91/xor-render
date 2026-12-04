//! 主JSON/GLB先限额与目录预检，再走glTF权威解析器。
use super::*;
impl CapturedSource {
    pub fn parse(&self) -> XorResult<ParsedSource> {
        let json_bytes = if self.main.starts_with(b"glTF") {
            if self.main.len() < 20
                || u32::from_le_bytes(self.main[4..8].try_into().expect("长度已检查")) != 2
            {
                return Err(XorError::message("GLB头/version无效"));
            }
            let total =
                u32::from_le_bytes(self.main[8..12].try_into().expect("长度已检查")) as usize;
            let count =
                u32::from_le_bytes(self.main[12..16].try_into().expect("长度已检查")) as usize;
            let end = 20usize.checked_add(count).ok_or_else(budget_error)?;
            if total != self.main.len() || end > total || &self.main[16..20] != b"JSON" {
                return Err(XorError::message("GLB JSON目录无效"));
            }
            &self.main[20..end]
        } else {
            self.main.as_slice()
        };
        if json_bytes.len() as u64 > self.limits.max_json_bytes {
            return Err(XorError::message("模型主JSON超过限额"));
        }
        // 有界JSON权威解析器会保留目录/字符串，GLB parser会复制BIN；先做保守逻辑准入。
        let parse_live = (self.main.len() as u64)
            .checked_mul(if self.main.starts_with(b"glTF") { 2 } else { 1 })
            .and_then(|n| {
                (json_bytes.len() as u64)
                    .checked_mul(16)
                    .and_then(|j| n.checked_add(j))
            })
            .ok_or_else(budget_error)?;
        if parse_live > self.limits.max_working_bytes {
            return Err(budget_error());
        }
        let json: serde_json::Value = serde_json::from_slice(json_bytes).map_err(io_error)?;
        let mut records = 0u64;
        for key in [
            "nodes",
            "scenes",
            "meshes",
            "materials",
            "textures",
            "images",
            "buffers",
            "bufferViews",
            "accessors",
            "animations",
            "skins",
        ] {
            records = records
                .checked_add(json[key].as_array().map_or(0, |a| a.len() as u64))
                .ok_or_else(budget_error)?;
        }
        for mesh in json["meshes"].as_array().into_iter().flatten() {
            records = records
                .checked_add(mesh["primitives"].as_array().map_or(0, |a| a.len() as u64))
                .ok_or_else(budget_error)?;
        }
        if records > self.limits.max_records.into() {
            return Err(XorError::message("模型来源目录超过record限额"));
        }
        let gltf = super::validation::parse(&self.main)?;
        Ok(ParsedSource { gltf, json })
    }
}
