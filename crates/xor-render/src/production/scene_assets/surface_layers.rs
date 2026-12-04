//! 新层实际角色与切线资格；原glTF来源MUST由同次资产Cook验证。
use super::{invalid, RenderSceneAssetsError};
use crate::production::{
    RenderMaterialSurface, RenderMaterialTextures, RenderMeshAsset, RenderSubmesh,
    RenderTextureAsset,
};
use std::collections::HashMap;

pub(super) fn validate_roles(
    textures: &RenderMaterialTextures,
    keys: &HashMap<&str, &RenderTextureAsset>,
    owner: &str,
) -> Result<(), RenderSceneAssetsError> {
    let a = textures.anisotropy.as_ref();
    let s = textures.sheen.as_ref();
    for (key, srgb) in [
        (a.and_then(|a| a.texture.as_deref()), false),
        (s.and_then(|s| s.color.as_deref()), true),
        (s.and_then(|s| s.roughness.as_deref()), false),
    ] {
        if let Some(key) = key {
            if keys.get(key).is_some_and(|texture| texture.srgb != srgb) {
                return Err(invalid(
                    "表面层纹理角色",
                    owner,
                    "各向异性RG/B和Sheen A必须线性Data，Sheen RGB必须sRGB颜色",
                ));
            }
        }
    }
    Ok(())
}

impl RenderMaterialSurface {
    /// 冷校验实际子槽；Xor手建顶点即作者TBN，不猜原glTF是否曾生成。
    /// 真实base normal可建立框架；coat normal不能顶替该资格。
    pub fn validate_anisotropy_geometry(
        &self,
        textures: &RenderMaterialTextures,
        mesh: &RenderMeshAsset,
        slot: &RenderSubmesh,
    ) -> Result<(), RenderSceneAssetsError> {
        if self.anisotropy.is_none() && textures.anisotropy.is_none() || textures.normal.is_some() {
            return Ok(());
        }
        let start = slot.index_start as usize;
        let end = slot
            .index_start
            .checked_add(slot.index_count)
            .ok_or_else(|| invalid("各向异性切线资格", &mesh.key, "子槽范围溢出"))?
            as usize;
        let indices = mesh
            .indices
            .get(start..end)
            .ok_or_else(|| invalid("各向异性切线资格", &mesh.key, "子槽范围越界"))?;
        if indices.is_empty() {
            return Err(invalid("各向异性切线资格", &mesh.key, "没有实际三角形顶点"));
        }
        for &index in indices {
            let vertex = mesh
                .vertices
                .get(index as usize)
                .ok_or_else(|| invalid("各向异性切线资格", &mesh.key, "顶点索引越界"))?;
            let n = vertex.normal.map(f64::from);
            let t = [vertex.tangent[0], vertex.tangent[1], vertex.tangent[2]].map(f64::from);
            let cross = [
                n[1] * t[2] - n[2] * t[1],
                n[2] * t[0] - n[0] * t[2],
                n[0] * t[1] - n[1] * t[0],
            ];
            let cross2 = cross.iter().map(|v| v * v).sum::<f64>();
            if n.iter().chain(&t).any(|v| !v.is_finite())
                || !cross2.is_finite()
                || cross2 == 0.0
                || vertex.tangent[3].abs() != 1.0
            {
                return Err(invalid(
                    "各向异性切线资格",
                    &mesh.key,
                    "声明各向异性且无base normal时实际N/T必须非退化且手性为±1",
                ));
            }
        }
        Ok(())
    }
}
