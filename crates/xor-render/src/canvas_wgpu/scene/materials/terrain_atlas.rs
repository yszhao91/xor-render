//! 在任何新材质绑定发布前检查实际驻留atlas，不把checker或无边框小尾当多层能力。
use super::{MaterialGpuCache, TextureQualityView};
use crate::{
    canvas_wgpu::{scene::textures::terrain_atlas, CanvasRenderError},
    production::ResolvedRenderMaterial,
};
pub(super) fn validate(
    material: &ResolvedRenderMaterial,
    cache: Option<&MaterialGpuCache>,
    future: Option<TextureQualityView<'_>>,
) -> Result<(), CanvasRenderError> {
    let Some(graph) = material.program.as_ref().and_then(|p| p.as_graph()) else {
        return Ok(());
    };
    let names = material.textures.texture_name_slots();
    for instruction in graph.instructions() {
        if let Some(slot) = instruction.operation.terrain_texture_slot() {
            let key =
                names[slot.ordinal() as usize].ok_or(CanvasRenderError::InvalidSceneMaterial {
                    reason: "三层地表图缺显式基础PBR纹理源",
                })?;
            if !material.textures.samplers.resolved()[slot.ordinal() as usize].uses_mipmaps() {
                return Err(CanvasRenderError::InvalidSceneMaterial {
                    reason: "三层地表atlas需要mip采样，不能禁mip后冒充远距过滤",
                });
            }
            let textures = match future {
                Some(view) => view.textures,
                None => cache.map_or(&[][..], |c| c.textures.residency_directory()),
            };
            let Some(texture) = textures.iter().find(|t| t.key == key) else {
                return Err(CanvasRenderError::InvalidTextureResidency {
                    texture_key: key.into(),
                    reason: "三层地表atlas尚未真正驻留，不能发布checker层",
                });
            };
            if !terrain_atlas::valid_extent(texture.extent, 2) {
                return Err(CanvasRenderError::InvalidTextureResidency {
                    texture_key: key.into(),
                    reason: "三层地表atlas缺正方形二次幂页或至少2×2独立层尾",
                });
            }
        }
    }
    Ok(())
}
