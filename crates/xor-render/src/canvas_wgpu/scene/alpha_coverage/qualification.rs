//! 首批面积Hash冷资格；真实概率来源/因子配对，不能默默退回硬剪裁或Blend。
use crate::{
    canvas_scene::CanvasSceneObject,
    canvas_wgpu::CanvasRenderError,
    production::{RenderMeshAsset, ResolvedRenderMaterial},
};
use xor_asset::TextureMipProvenance;

pub(in crate::canvas_wgpu::scene) fn validate_material(
    material: &ResolvedRenderMaterial,
    provenance: Option<TextureMipProvenance>,
) -> Result<(), CanvasRenderError> {
    crate::production::validate_material_mask_coverage(
        &material.surface,
        &material.textures,
        material.program.is_some(),
        provenance,
    )
    .map_err(|e| CanvasRenderError::InvalidTextureMipProvenance {
        texture_key: e.texture_key,
        reason: e.reason.into(),
    })
}

pub(in crate::canvas_wgpu::scene) fn validate_object(
    object: &CanvasSceneObject,
    instance_alpha: f32,
) -> Result<(), CanvasRenderError> {
    if object.wind.is_some() || instance_alpha != 1. {
        return Err(invalid("面积AlphaHash首批拒绝wind/skinning/可变实例alpha"));
    }
    Ok(())
}

/// 原GeometryKey每唯一网格只调用一次，不按逐株重复遍历顶点或新增持久缓存。
pub(in crate::canvas_wgpu::scene) fn validate_geometry(
    mesh: &RenderMeshAsset,
) -> Result<(), CanvasRenderError> {
    if mesh.animation.is_some()
        || mesh.vertices.iter().any(|v| {
            v.position
                .iter()
                .any(|p| !p.is_finite() || p.abs() > 65536.)
        })
    {
        return Err(invalid(
            "面积AlphaHash只支持静态且局部位置不超过65536米的真实几何",
        ));
    }
    Ok(())
}

fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneMaterial { reason }
}
