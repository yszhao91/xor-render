//! Native冷/热路径共用同一材质准入，不另存一份材质作者。
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{RenderAlphaMode, RenderMaterialSurface, RenderMaterialTextures},
};
pub(in crate::canvas_wgpu::scene) fn validate_material(
    surface: &RenderMaterialSurface,
    textures: &RenderMaterialTextures,
    graph: bool,
) -> Result<(), CanvasRenderError> {
    if surface.alpha_mode != RenderAlphaMode::Opaque
        || surface.base_color[3] != 1.0
        || textures.texture_name_slots().iter().any(Option::is_some)
        || graph
        || surface.emissive_strength != 0.0
        || surface.ior.is_some()
        || surface.mask_coverage != xor_asset::MaterialMaskCoverage::HardCutoff
        || surface.clearcoat.is_some()
        || surface.specular.is_some()
        || surface.transmission.is_some()
        || surface.volume.is_some()
        || surface.sheen.is_some()
        || surface.anisotropy.is_some()
    {
        return Err(CanvasRenderError::UnsupportedNativePrimitive {
            feature: "原生线仅支持Opaque纯色，纹理/图/光学层尚未支持",
        });
    }
    Ok(())
}
