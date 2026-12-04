//! 冷来源目录只借规范payload，不发布缺失来源或重复键。
use super::source::invalid;
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{RenderAssetSnapshot, RenderTerrainControlAsset},
};
use std::collections::HashMap;
pub(in crate::canvas_wgpu::scene) fn validate_assets(
    assets: &RenderAssetSnapshot,
) -> Result<HashMap<String, RenderTerrainControlAsset>, CanvasRenderError> {
    if assets
        .textures
        .iter()
        .any(|t| t.key.starts_with("__xor_terrain_control:"))
    {
        return Err(invalid("普通纹理不能占用Control内部图资源域"));
    }
    let mut result = HashMap::new();
    for asset in &assets.terrain_controls {
        if !super::ControlSourceKey::from_asset(asset).validates(asset.source())
            || result
                .insert(asset.key().to_owned(), asset.clone())
                .is_some()
        {
            return Err(invalid("Control同版来源目录无效/重复"));
        }
    }
    Ok(result)
}
