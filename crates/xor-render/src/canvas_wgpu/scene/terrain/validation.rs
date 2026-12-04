//! Terrain目录必须同future mesh/cold资产先验；缺网格不能偷回Primitive Plane。
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{RenderAssetSnapshot, RenderTerrainGridAsset},
};
use std::collections::HashMap;
pub(in crate::canvas_wgpu::scene) fn assets(
    assets: &RenderAssetSnapshot,
    limit: u64,
) -> Result<HashMap<String, RenderTerrainGridAsset>, CanvasRenderError> {
    let mut result = HashMap::new();
    for pair in &assets.terrain_grids {
        let mesh = assets.mesh(pair.mesh_key()).ok_or_else(invalid)?;
        pair.validate_against_mesh(mesh, limit)
            .map_err(|_| invalid())?;
        if assets
            .mesh_lods
            .iter()
            .any(|l| l.base_mesh_key == pair.mesh_key())
        {
            return Err(invalid());
        }
        if result
            .insert(pair.mesh_key().to_owned(), pair.clone())
            .is_some()
        {
            return Err(invalid());
        }
    }
    Ok(result)
}
pub(in crate::canvas_wgpu::scene) fn scene(
    scene: &crate::canvas_scene::CanvasSceneSnapshot,
    terrains: &HashMap<String, RenderTerrainGridAsset>,
) -> Result<(), CanvasRenderError> {
    crate::canvas_scene::validate_terrain_directory(scene).map_err(|_| invalid())?;
    for binding in &scene.terrain_bindings {
        let pair = terrains.get(&binding.mesh_key()).ok_or_else(invalid)?;
        if pair.size() != binding.size
            || pair.settings() != binding.settings
            || [pair.source().width(), pair.source().height()] != binding.resolution
        {
            return Err(invalid());
        }
    }
    Ok(())
}
fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_terrain_source".into(),
        reason: "地形来源/Actor/fine mesh/设置未同版通过冷准入",
    }
}
