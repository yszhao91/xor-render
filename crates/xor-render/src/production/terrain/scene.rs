//! 原Scene与typed配对目录共用纯门；不能把terrain:误当普通mesh失配后回平面。
pub(in crate::production) fn validate(
    scene: &crate::canvas_scene::CanvasSceneSnapshot,
    assets: &crate::production::RenderAssetSnapshot,
) -> xor_base::XorResult<()> {
    crate::canvas_scene::validate_terrain_directory(scene)?;
    for binding in &scene.terrain_bindings {
        if let Some(key) = &binding.control_map {
            if assets.terrain_control(key).is_none() {
                return Err(super::validation::error("地形控制图缺同版真实来源"));
            }
        }
        let pair = assets
            .terrain_grid(&binding.mesh_key())
            .ok_or_else(|| super::validation::error("地形缺真实源/fine配对"))?;
        if pair.size() != binding.size
            || pair.settings() != binding.settings
            || [pair.source().width(), pair.source().height()] != binding.resolution
        {
            return Err(super::validation::error(
                "地形Actor设置/分辨率与同版源不匹配",
            ));
        }
    }
    Ok(())
}
