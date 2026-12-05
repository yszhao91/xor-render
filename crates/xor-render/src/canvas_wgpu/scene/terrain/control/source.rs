//! 控制GPU身份与原高度/矩阵身份分开；版本、完整摘要和布局共同证明可复用。
use crate::{canvas_wgpu::CanvasRenderError, production::RenderTerrainControlAsset};
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene) struct ControlSourceKey {
    pub asset_key: String,
    pub revision: u64,
    pub digest: [u8; 32],
    pub dimensions: [u32; 2],
    pub version: u32,
}
impl ControlSourceKey {
    pub(in crate::canvas_wgpu::scene) fn from_asset(asset: &RenderTerrainControlAsset) -> Self {
        Self {
            asset_key: asset.key().into(),
            revision: asset.revision(),
            digest: asset.source().source_digest(),
            dimensions: [asset.source().width(), asset.source().height()],
            version: xor_asset::TERRAIN_CONTROL_VERSION,
        }
    }
    pub(super) fn validates(&self, source: &xor_asset::TerrainControlPayload) -> bool {
        !self.asset_key.trim().is_empty()
            && self.revision > 0
            && self.version == xor_asset::TERRAIN_CONTROL_VERSION
            && self.dimensions == [source.width(), source.height()]
            && self.digest == source.source_digest()
    }
}
pub(super) fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneMaterial { reason }
}

/// 只有规范静态地形基础PBR才接控图；不存在/未Ready不能回退假全零。
pub(in crate::canvas_wgpu::scene) fn binding_key(
    object: &crate::canvas_scene::CanvasSceneObject,
    control_map: Option<&str>,
    assets: &std::collections::HashMap<String, RenderTerrainControlAsset>,
    normal: bool,
    material: &crate::production::ResolvedRenderMaterial,
) -> Result<Option<ControlSourceKey>, CanvasRenderError> {
    let Some(key) = control_map else {
        return Ok(None);
    };
    if !normal
        || object.wind.is_some()
        || material.surface.alpha_mode == crate::production::RenderAlphaMode::Blend
    {
        return Err(invalid(
            "控制图只支持已Ready同源fine的静态Opaque/Mask地形PBR",
        ));
    }
    let source = assets
        .get(key)
        .ok_or_else(|| invalid("控制图引用未进入同版成功资产目录"))?;
    let graph = material
        .program
        .as_ref()
        .and_then(|p| p.as_graph())
        .ok_or_else(|| invalid("控制图必须绑定正式地表材质图"))?;
    if !graph.instructions().iter().any(|i| {
        matches!(
            i.operation,
            xor_asset::MaterialGraphOperation::TerrainWeights { .. }
        )
    }) || !graph.accepts_extra_texture_samples(4)
    {
        return Err(invalid("控制图缺地表权重或实际联合采样超出预算"));
    }
    Ok(Some(ControlSourceKey::from_asset(source)))
}
