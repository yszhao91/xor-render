//! Native只投影原颜色/实例合同；不接受未实现的曲面材质和动态形变。
use crate::{
    canvas_scene::CanvasSceneObject,
    canvas_wgpu::CanvasRenderError,
    production::{RenderMeshAsset, RenderPrimitiveBinding, ResolvedRenderMaterial},
};
pub(super) fn validate(
    primitive: RenderPrimitiveBinding,
    object: &CanvasSceneObject,
    material: &ResolvedRenderMaterial,
    mesh: Option<&RenderMeshAsset>,
    proxy: bool,
    lightmap: bool,
) -> Result<(), CanvasRenderError> {
    if primitive.is_surface() {
        return Ok(());
    }
    if !primitive.is_authored_line() {
        return Err(CanvasRenderError::UnsupportedNativePrimitive {
            feature: "点marker尚未实现",
        });
    }
    super::super::super::native_lines::validate_material(
        &material.surface,
        &material.textures,
        material.program.is_some(),
    )?;
    if object.wind.is_some_and(|w| w.enabled)
        || mesh.is_some_and(|m| m.animation.is_some())
        || proxy
        || lightmap
    {
        return Err(CanvasRenderError::UnsupportedNativePrimitive {
            feature: "原生线首片仅静态Opaque纯色，不支持纹理/图/光学层/风/动态/代理/光照贴图",
        });
    }
    Ok(())
}
