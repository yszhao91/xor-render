//! 15槽批次的新增三槽采样/UV身份；共享原图片资源而保留每槽作者采样。
use crate::production::{RenderMaterialTextures, TextureSamplerDescriptor, TextureUvTransform};
pub(super) fn slots(
    textures: &RenderMaterialTextures,
) -> ([TextureSamplerDescriptor; 3], [TextureUvTransform; 3]) {
    let a = textures.anisotropy.as_ref();
    let s = textures.sheen.as_ref();
    let aniso = a.map(|v| v.samplers.resolved()[0]).unwrap_or_default();
    let sheen = s.map(|v| v.samplers.resolved()).unwrap_or_default();
    let aniso_uv = a.map(|v| v.coordinates.resolved()[0]).unwrap_or_default();
    let sheen_uv = s.map(|v| v.coordinates.resolved()).unwrap_or_default();
    (
        [aniso, sheen[0], sheen[1]],
        [aniso_uv, sheen_uv[0], sheen_uv[1]],
    )
}

pub(super) fn validate_anisotropy(
    material: &crate::production::ResolvedRenderMaterial,
    mesh: Option<&crate::production::RenderMeshAsset>,
    lod: Option<&crate::production::ResolvedMeshLodChain>,
    slot: usize,
    object: &str,
) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
    let check = |mesh: &crate::production::RenderMeshAsset| {
        let s = mesh.submeshes.get(slot).ok_or(
            crate::canvas_wgpu::CanvasRenderError::InvalidSceneInstance {
                object_id: object.into(),
                reason: "实际各向异性LOD槽不存在",
            },
        )?;
        material
            .surface
            .validate_anisotropy_geometry(&material.textures, mesh, s)
            .map_err(
                |_| crate::canvas_wgpu::CanvasRenderError::InvalidSceneInstance {
                    object_id: object.into(),
                    reason: "实际各向异性几何缺有效NORMAL/TANGENT与handedness，且无base normal资格",
                },
            )
    };
    if let Some(mesh) = mesh {
        check(mesh)?;
    }
    if let Some(lod) = lod {
        for mesh in lod.meshes() {
            check(mesh)?;
        }
    }
    Ok(())
}

/// 原各层UV1资格正文；不让新增native装配继续膨胀builder。
pub(super) fn validate_uv1(
    needed: bool,
    family: &super::geometry_family::GeometryFamily,
    index: usize,
    id: &str,
) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
    if needed
        && family
            .levels
            .iter()
            .any(|level| !level.submeshes[index].uv1_available)
    {
        return Err(
            crate::canvas_wgpu::CanvasRenderError::InvalidSceneInstance {
                object_id: id.to_owned(),
                reason: "实际纹理槽要求UV1，但网格或某LOD层未提供UV1",
            },
        );
    }
    Ok(())
}

/// 原表面/坐标数值准入，装配器只承担逐源调度。
pub(super) fn validate_material(
    material: &crate::production::ResolvedRenderMaterial,
    object: &str,
) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
    material
        .surface
        .validate_clearcoat(&material.textures)
        .and_then(|_| material.surface.validate_specular(&material.textures))
        .and_then(|_| material.surface.validate_glass(&material.textures))
        .and_then(|_| material.surface.validate_surface_layers(&material.textures))
        .and_then(|_| material.textures.validate_coordinates())
        .map_err(
            |_| crate::canvas_wgpu::CanvasRenderError::InvalidSceneInstance {
                object_id: object.into(),
                reason: "实际材质纹理坐标必须为0/1且全部变换有限",
            },
        )?;
    Ok(())
}
