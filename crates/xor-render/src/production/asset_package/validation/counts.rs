//! 原记录计数职责迁移；新增GI目录沿同总额度而非另增配额。
use super::*;
/// 先限制目录规模；后续联合bank准入不能先遍历无限资产记录。
pub(in crate::production::asset_package) fn counts(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    stats: &mut Stats,
) -> Result<(), Error> {
    let values = [
        assets.textures.len(),
        assets.meshes.len(),
        assets.mesh_lods.len(),
        assets.materials.len(),
        assets.material_instances.len(),
        assets.normal_statistics.len(),
        assets.environments.len(),
        assets.lightmaps.len(),
        assets.terrain_grids.len(),
        assets.terrain_controls.len(),
    ];
    let mut total = 0;
    for n in values {
        add(
            "资产总数",
            &mut total,
            n as u64,
            limits.max_asset_records.into(),
        )?;
    }
    stats.texture_count = values[0] as u32;
    stats.environment_count = values[6] as u32;
    stats.lightmap_count = values[7] as u32;
    stats.terrain_control_count = values[9] as u32;
    stats.terrain_count = values[8] as u32;
    stats.mesh_count = values[1] as u32;
    stats.lod_chain_count = values[2] as u32;
    stats.material_count = values[3] as u32;
    stats.material_instance_count = values[4] as u32;
    let mut mips = 0;
    let mut submeshes = 0;
    for texture in &assets.textures {
        add(
            "mip引用数",
            &mut mips,
            texture.mips.len() as u64,
            limits.max_mip_references.into(),
        )?;
        limit("单纹理mip数", texture.mips.len() as u64, 32)?;
        if let Some(chain) = &texture.cooked_bc7 {
            add(
                "mip引用数",
                &mut mips,
                chain.mips.len() as u64,
                limits.max_mip_references.into(),
            )?;
            limit("单BC7链mip数", chain.mips.len() as u64, 32)?;
        }
    }
    normal_moments::counts(assets, limits, &mut mips)?;
    for mesh in &assets.meshes {
        add(
            "子网格数",
            &mut submeshes,
            mesh.submeshes.len() as u64,
            limits.max_submesh_records.into(),
        )?;
    }
    Ok(())
}
