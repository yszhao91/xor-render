//! 包发布与运行时共用的场景/资产严格闭包；不会采用预览回退。
#[cfg(test)]
mod coverage_usage_tests;
mod environment;
#[cfg(test)]
mod environment_tests;
mod glass;
mod math;
#[cfg(test)]
mod mip_usage_tests;
mod references;
mod reflection_probes;
mod surface_layers;
#[cfg(test)]
mod tests;

use super::RenderAssetSnapshot;
use crate::canvas_scene::CanvasSceneSnapshot;

/// 可定位的冷场景验证错误；未触碰GPU或运行时行为。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSceneAssetsError {
    pub domain: &'static str,
    pub key: String,
    pub reason: String,
}

impl std::fmt::Display for RenderSceneAssetsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}：{}", self.domain, self.key, self.reason)
    }
}
impl std::error::Error for RenderSceneAssetsError {}

fn invalid(domain: &'static str, key: &str, reason: impl ToString) -> RenderSceneAssetsError {
    RenderSceneAssetsError {
        domain,
        key: key.into(),
        reason: reason.to_string(),
    }
}

/// 完整冷验证成功才允许发布包或启动Host；真实Device准入仍单独负责。
pub fn validate_render_scene_assets(
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> Result<(), RenderSceneAssetsError> {
    validate_render_scene_assets_prepared(scene, assets).map(|_| ())
}

/// 同批验证直接返回原已解析库；不再让CPU候选重复编译/验证相同输入。
pub(crate) fn validate_render_scene_assets_prepared(
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> Result<super::CompiledMaterialLibrary, RenderSceneAssetsError> {
    math::validate(scene)?;
    super::terrain::scene::validate(scene, assets).map_err(|e| invalid("地形场景", "", e))?;
    let materials = super::asset_package::validate_snapshot_for_scene(assets)
        .map_err(|error| invalid("渲染资产", "", error))?;
    environment::validate_reference(scene, assets)?;
    reflection_probes::validate(scene, assets)?;
    references::validate(scene, assets, &materials)?;
    Ok(materials)
}
