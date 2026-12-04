//! Scene/发布共用的后处理根资格；同materials目录，不将Post伪装成Surface fallback。
use super::RenderAssetSnapshot;
use std::sync::Arc;
impl RenderAssetSnapshot {
    pub fn post_process_material(
        &self,
        key: &str,
    ) -> Result<&Arc<xor_asset::PostProcessMaterialProgram>, String> {
        let mut matches = self.materials.iter().filter(|m| m.key == key);
        let material = matches
            .next()
            .ok_or_else(|| format!("Scene后处理材质不存在：{key}"))?;
        if matches.next().is_some() {
            return Err(format!("Scene后处理材质键重复：{key}"));
        }
        material.validate().map_err(|e| e.to_string())?;
        material
            .program
            .as_ref()
            .and_then(|p| p.post_process())
            .ok_or_else(|| format!("Scene后处理引用必须是PostProcess域：{key}"))
    }
}

#[cfg(test)]
mod tests;
