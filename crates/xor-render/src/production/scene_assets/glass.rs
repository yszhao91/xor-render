//! 只有实际可能走正厚光程的冷材质才要求原始mesh度量；None绝非单位矩阵。
use super::{invalid, RenderSceneAssetsError};
use crate::production::{RenderMaterialSurface, RenderMaterialTextures};
pub(super) fn validate_metric(
    surface: &RenderMaterialSurface,
    textures: &RenderMaterialTextures,
    source: Option<xor_asset::ModelVolumeTransform>,
    owner: &str,
) -> Result<(), RenderSceneAssetsError> {
    let transmitting = surface.transmission.is_some_and(|t| t.factor > 0.)
        && !(surface.metallic == 1. && textures.metallic_roughness.is_none());
    if transmitting && surface.volume.is_some_and(|v| v.thickness > 0.) {
        source
            .ok_or_else(|| {
                invalid(
                    "体积度量",
                    owner,
                    "正厚度玻璃缺少作者mesh到已烘焙网格的真实变换",
                )
            })?
            .validate()
            .map_err(|e| invalid("体积度量", owner, e))?;
    }
    Ok(())
}
