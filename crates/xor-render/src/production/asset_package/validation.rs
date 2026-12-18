//! 源快照和解码结果共用语义门禁；不把材质/LOD的预览fallback当完整发布。
use super::{
    RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits,
    RenderAssetPackageStats as Stats,
    banks::SourceBanks,
    error::{add, limit},
    material_budget,
};
use crate::production::{
    CompiledMaterialLibrary, MeshLodAssetCatalog, RenderAssetSnapshot, RenderMaterialTextures,
};
use std::collections::HashSet;
#[path = "validation/counts.rs"]
mod count_validation;
pub(super) use count_validation::counts;
#[path = "validation/animation.rs"]
mod animation;
#[path = "validation/environments.rs"]
mod environments;
#[path = "validation/lightmaps.rs"]
mod lightmaps;
#[path = "validation/normal_moments.rs"]
mod normal_moments;

pub(super) fn data(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    stats: &mut Stats,
) -> Result<(), Error> {
    counts(assets, limits, stats)?;
    let mut strings = 0;
    let mut submeshes = 0;
    let mut mips = 0;
    let mut levels = 0;
    let mut texture_keys = HashSet::new();
    let mut mesh_keys = HashSet::new();
    let mut material_keys = HashSet::new();
    let mut texture_validation = super::texture_validation::TextureValidationCache::default();
    for m in &assets.materials {
        text(&m.key, limits, &mut strings)?;
        unique(&mut material_keys, &m.key, "材质")?;
    }
    for m in &assets.material_instances {
        text(&m.key, limits, &mut strings)?;
        unique(&mut material_keys, &m.key, "材质")?;
    }
    for t in &assets.textures {
        text(&t.key, limits, &mut strings)?;
        unique(&mut texture_keys, &t.key, "纹理")?;
        add(
            "mip引用数",
            &mut mips,
            t.mips.len() as u64,
            limits.max_mip_references.into(),
        )?;
        if let Some(chain) = &t.cooked_bc7 {
            add(
                "mip引用数",
                &mut mips,
                chain.mips.len() as u64,
                limits.max_mip_references.into(),
            )?;
        }
        texture_validation.validate(t)?;
    }
    super::program_budget::text(assets, limits, &mut strings)?;
    normal_moments::data(assets, limits, &mut strings, &mut mips)?;
    environments::data(assets, limits, &mut strings)?;
    lightmaps::data(assets, limits, &mut strings)?;
    animation::data(assets, limits, &mut strings)?;
    let mut control_keys = HashSet::new();
    for control in &assets.terrain_controls {
        text(control.key(), limits, &mut strings)?;
        unique(&mut control_keys, control.key(), "控制源")?;
        if control.revision() == 0 {
            return Err(Error::invalid("控制源", control.key(), "修订必须非零"));
        }
        xor_asset::encoded_terrain_control_payload_byte_len(
            control.source(),
            super::banks::control_budget::codec_limits(limits, 0),
        )
        .map_err(|e| Error::invalid("控制源", control.key(), e))?;
    }
    let mut terrain_keys = HashSet::new();
    for pair in &assets.terrain_grids {
        text(pair.mesh_key(), limits, &mut strings)?;
        unique(&mut terrain_keys, pair.mesh_key(), "地形")?;
        let mesh = assets
            .mesh(pair.mesh_key())
            .ok_or_else(|| Error::invalid("地形", pair.mesh_key(), "fine网格缺失"))?;
        pair.validate_against_mesh(mesh, limits.max_decoded_payload_bytes)
            .map_err(|e| Error::invalid("地形", pair.mesh_key(), e))?;
        if assets
            .mesh_lods
            .iter()
            .any(|l| l.base_mesh_key == pair.mesh_key())
        {
            return Err(Error::invalid(
                "地形",
                pair.mesh_key(),
                "不能混用普通作者LOD",
            ));
        }
    }
    for m in &assets.meshes {
        text(&m.key, limits, &mut strings)?;
        unique(&mut mesh_keys, &m.key, "网格")?;
        limit("网格顶点数", m.vertices.len() as u64, u32::MAX.into())?;
        limit("网格索引数", m.indices.len() as u64, u32::MAX.into())?;
        add(
            "子网格数",
            &mut submeshes,
            m.submeshes.len() as u64,
            limits.max_submesh_records.into(),
        )?;
        m.validate()
            .map_err(|e| Error::invalid("网格", &m.key, e))?;
        for sub in &m.submeshes {
            if let Some(edges) = &sub.edge_indices {
                limit("边索引数", edges.len() as u64, u32::MAX.into())?;
            }
            if let Some(key) = &sub.default_material {
                text(key, limits, &mut strings)?;
            }
        }
    }
    for m in &assets.materials {
        text(&m.label, limits, &mut strings)?;
        texture_names(&m.textures, &texture_keys, limits, &mut strings)?;
    }
    for m in &assets.material_instances {
        text(&m.label, limits, &mut strings)?;
        text(&m.parent, limits, &mut strings)?;
        require(&material_keys, &m.parent, "材质父资源")?;
        texture_names(&m.overrides.textures, &texture_keys, limits, &mut strings)?;
    }
    for chain in &assets.mesh_lods {
        text(&chain.base_mesh_key, limits, &mut strings)?;
        limit(
            "单LOD链层数",
            chain.levels.len() as u64,
            limits.max_lod_levels_per_chain.into(),
        )?;
        add(
            "LOD引用数",
            &mut levels,
            chain.levels.len() as u64,
            limits.max_lod_level_references.into(),
        )?;
        for l in &chain.levels {
            text(&l.mesh_key, limits, &mut strings)?;
        }
    }
    let catalog = MeshLodAssetCatalog::new(&assets.meshes, &assets.mesh_lods)
        .map_err(|e| Error::invalid("LOD", "", e))?;
    for chain in &assets.mesh_lods {
        let resolved = catalog
            .resolve(&chain.base_mesh_key)
            .map_err(|e| Error::invalid("LOD", &chain.base_mesh_key, e))?;
        if resolved.as_ref().is_none_or(|r| r.fallback().is_some()) {
            return Err(Error::invalid(
                "LOD",
                &chain.base_mesh_key,
                "作者层缺失或修订失配",
            ));
        }
    }
    Ok(())
}
fn text(value: &str, limits: Limits, total: &mut u64) -> Result<(), Error> {
    limit(
        "单字符串字节",
        value.len() as u64,
        limits.max_string_bytes.into(),
    )?;
    add(
        "全部字符串字节",
        total,
        value.len() as u64,
        limits.max_total_string_bytes,
    )
}
fn unique<'a>(
    keys: &mut HashSet<&'a str>,
    key: &'a str,
    domain: &'static str,
) -> Result<(), Error> {
    if key.trim().is_empty() {
        return Err(Error::invalid(domain, key, "空键"));
    }
    keys.try_reserve(1).map_err(|_| Error::AllocationFailed)?;
    if !keys.insert(key) {
        return Err(Error::invalid(domain, key, "重复键"));
    }
    Ok(())
}
fn require(keys: &HashSet<&str>, key: &str, domain: &'static str) -> Result<(), Error> {
    if !keys.contains(key) {
        return Err(Error::invalid(domain, key, "明确引用的资源不存在"));
    }
    Ok(())
}
fn texture_names(
    t: &RenderMaterialTextures,
    keys: &HashSet<&str>,
    limits: Limits,
    strings: &mut u64,
) -> Result<(), Error> {
    for key in t.texture_keys() {
        text(key, limits, strings)?;
        require(keys, key, "材质纹理")?;
    }
    Ok(())
}

/// sibling场景闭包检查复用一次冷预检与解析结果，不再次编译整目录。
pub(in crate::production) fn validate_snapshot_for_scene(
    assets: &RenderAssetSnapshot,
) -> Result<CompiledMaterialLibrary, Error> {
    // 已构造的地形持有同一批 Arc。此处只建借用索引，不再次解码或分配这些数组。
    // 普通资产仍按原限额核验，文件读写入口继续严格采用调用方给出的容量。
    let mut limits = Limits::default();
    for pair in &assets.terrain_grids {
        let bytes = pair.working_bytes();
        for value in [
            &mut limits.max_payload_bytes,
            &mut limits.max_decoded_payload_bytes,
        ] {
            *value = value
                .checked_add(bytes)
                .ok_or_else(|| Error::invalid("地形", pair.mesh_key(), "场景驻留容量溢出"))?;
        }
    }
    let mut stats = Stats::default();
    counts(assets, limits, &mut stats)?;
    let _banks = SourceBanks::collect(assets, limits, &mut stats)?;
    data(assets, limits, &mut stats)?;
    material_budget::compile(assets, limits, &mut stats)
}

/// 作者D以内没有任何已有层时，任何Device min(D,cap)都不能成功。
pub(super) fn policy(
    assets: &RenderAssetSnapshot,
    options: &crate::production::RuntimeRenderOptions,
) -> Result<(), Error> {
    if let crate::production::MaterialTextureResidencyPolicy::MaxDimension(d) =
        options.renderer_config().material_texture_residency
    {
        for texture in &assets.textures {
            if !texture.mips.iter().any(|m| m.width.max(m.height) <= d) {
                return Err(Error::invalid(
                    "纹理驻留",
                    &texture.key,
                    "完整作者短链缺少请求尺寸以内的mip",
                ));
            }
        }
    }
    Ok(())
}
