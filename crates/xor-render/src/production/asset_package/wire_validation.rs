//! 元数据引用和作者层先闭合，避免非法目录在拒绝前创建大型typed Arc。
use super::{
    RenderAssetPackageError as Error,
    wire::{geometry::WireMesh, texture::WireTexture},
};
use crate::production::{
    MaterialTextureResidencyPolicy, RenderAssetSnapshot, RenderMaterialTextures,
    RuntimeRenderOptions,
};
use std::collections::{HashMap, HashSet};

pub(super) fn validate(
    textures: &[WireTexture],
    meshes: &[WireMesh],
    assets: &RenderAssetSnapshot,
    options: &RuntimeRenderOptions,
) -> Result<(), Error> {
    let mut texture_keys = HashSet::new();
    texture_keys
        .try_reserve(textures.len())
        .map_err(|_| Error::AllocationFailed)?;
    for t in textures {
        if t.key.trim().is_empty() || !texture_keys.insert(t.key.as_str()) {
            return Err(Error::invalid("纹理", &t.key, "空键或重复键"));
        }
        if let MaterialTextureResidencyPolicy::MaxDimension(d) =
            options.renderer_config().material_texture_residency
        {
            if !t.fits_dimension(d) {
                return Err(Error::invalid(
                    "纹理驻留",
                    &t.key,
                    "完整作者短链缺少请求mip",
                ));
            }
        }
    }
    for t in assets.materials.iter().map(|m| &m.textures).chain(
        assets
            .material_instances
            .iter()
            .map(|m| &m.overrides.textures),
    ) {
        validate_textures(t, &texture_keys)?;
    }
    let mut mesh_keys = HashMap::new();
    mesh_keys
        .try_reserve(meshes.len())
        .map_err(|_| Error::AllocationFailed)?;
    for m in meshes {
        if m.key.trim().is_empty() || mesh_keys.insert(m.key.as_str(), m).is_some() {
            return Err(Error::invalid("网格", &m.key, "空键或重复键"));
        }
    }
    let mut bases = HashSet::new();
    bases
        .try_reserve(assets.mesh_lods.len())
        .map_err(|_| Error::AllocationFailed)?;
    for chain in &assets.mesh_lods {
        chain
            .validate()
            .map_err(|e| Error::invalid("LOD", &chain.base_mesh_key, e))?;
        if !bases.insert(chain.base_mesh_key.as_str()) {
            return Err(Error::invalid("LOD", &chain.base_mesh_key, "重复原层链"));
        }
        let base = mesh_keys
            .get(chain.base_mesh_key.as_str())
            .filter(|m| m.revision == chain.base_revision)
            .ok_or_else(|| Error::invalid("LOD", &chain.base_mesh_key, "原层缺失或修订失配"))?;
        for level in &chain.levels {
            let mesh = mesh_keys
                .get(level.mesh_key.as_str())
                .filter(|m| m.revision == level.revision)
                .ok_or_else(|| Error::invalid("LOD", &level.mesh_key, "作者层缺失或修订失配"))?;
            if base.submeshes.len() != mesh.submeshes.len()
                || base.submeshes.iter().zip(&mesh.submeshes).any(|(a, b)| {
                    a.slot != b.slot
                        || a.material != b.material
                        || a.tangent_tex_coord != b.tangent_tex_coord
                })
            {
                return Err(Error::invalid("LOD", &level.mesh_key, "子网格材质布局失配"));
            }
        }
    }
    Ok(())
}
fn validate_textures(t: &RenderMaterialTextures, keys: &HashSet<&str>) -> Result<(), Error> {
    for key in t.texture_keys() {
        if !keys.contains(key) {
            return Err(Error::invalid("材质纹理", key, "明确引用的资源不存在"));
        }
    }
    Ok(())
}
