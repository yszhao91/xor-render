//! 完整validator的一次性同源目录：仅附属于原候选，不建立银行或全局memo。
use super::super::{SceneRenderer, mesh::ResolvedMeshLods};
use super::{PreparedSceneCpu, budget, publication::invalid};
use crate::{
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceLease},
    production::{
        CompiledMaterialLibrary, RenderAssetSnapshot, RenderMeshAsset, RenderTerrainControlAsset,
        RenderTerrainGridAsset,
    },
};
use std::collections::HashMap;

#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct CpuAssetSources {
    pub materials: CompiledMaterialLibrary,
    pub meshes: HashMap<String, RenderMeshAsset>,
    pub terrains: HashMap<String, RenderTerrainGridAsset>,
    pub controls: HashMap<String, RenderTerrainControlAsset>,
    pub resolved_lods: ResolvedMeshLods,
}
pub(in crate::canvas_wgpu::scene) struct CpuAssetSourcePlan {
    pub directories: CpuAssetSources,
    pub lease: ResourceLease,
}
/// 调用者持同一次完整验证的冻结输入；只比较本请求更窄额度，不再次散列fine。
pub(super) fn validated_terrains(
    assets: &RenderAssetSnapshot,
    limit: u64,
) -> Result<HashMap<String, RenderTerrainGridAsset>, CanvasRenderError> {
    let mut result = HashMap::new();
    for pair in &assets.terrain_grids {
        if pair.working_bytes() > limit {
            return Err(invalid("已验证地形来源超过当前CPU请求额度"));
        }
        result.insert(pair.mesh_key().to_owned(), pair.clone());
    }
    Ok(result)
}
impl CpuAssetSources {
    /// 原目录clone的真实容器容量/字符串及子槽容量；共享Arc载荷不重复计字节。
    pub(super) fn clone_bytes(&self) -> u64 {
        fn map<K, V>(map: &HashMap<K, V>) -> u64 {
            map.capacity() as u64 * (std::mem::size_of::<(K, V)>() as u64 + 16)
        }
        fn mesh(mesh: &RenderMeshAsset) -> u64 {
            mesh.key.capacity() as u64
                + mesh.submeshes.capacity() as u64
                    * std::mem::size_of::<crate::production::RenderSubmesh>() as u64
                + mesh
                    .submeshes
                    .iter()
                    .filter_map(|s| s.default_material.as_ref())
                    .map(|s| s.capacity() as u64)
                    .sum::<u64>()
        }
        let mut n = map(&self.meshes)
            .saturating_add(map(&self.terrains))
            .saturating_add(map(&self.controls))
            .saturating_add(map(&self.resolved_lods))
            .saturating_add(self.materials.cold_directory_capacity_bytes());
        for (key, m) in &self.meshes {
            n = n
                .saturating_add(key.capacity() as u64)
                .saturating_add(mesh(m));
        }
        for key in self.terrains.keys().chain(self.controls.keys()) {
            n = n.saturating_add(key.capacity() as u64);
        }
        for (key, chain) in &self.resolved_lods {
            n = n
                .saturating_add(key.capacity() as u64)
                .saturating_add(
                    chain.meshes.capacity() as u64 * std::mem::size_of::<RenderMeshAsset>() as u64,
                )
                .saturating_add(chain.geometric_errors.capacity() as u64 * 4);
            for m in chain.meshes() {
                n = n.saturating_add(mesh(m));
            }
        }
        n
    }
}
impl PreparedSceneCpu {
    /// 用原Arc分类先拒新源，再比较完整描述；不手写另一份易遗漏材质扩展的比较器。
    pub(in crate::canvas_wgpu) fn matches_source_assets(
        &self,
        assets: &RenderAssetSnapshot,
    ) -> bool {
        self.assets.render_asset_changes(assets).is_empty() && self.assets == *assets
    }
}
impl SceneRenderer {
    /// 只借本实例未消费候选的同源资格；未知/变化/恢复仍走原完整计划。
    pub(in crate::canvas_wgpu::scene) fn reuse_cpu_asset_sources(
        &self,
        assets: &RenderAssetSnapshot,
        rebuild: bool,
    ) -> Result<Option<CpuAssetSourcePlan>, CanvasRenderError> {
        if rebuild {
            return Ok(None);
        }
        let slot = self.cpu_preparation.candidate.borrow();
        let Some(prepared) = slot.as_ref() else {
            return Ok(None);
        };
        if !prepared.matches_source_assets(assets)
            || !self
                .cpu_preparation
                .profile
                .as_ref()
                .is_some_and(|profile| profile.same_scope(&prepared.profile))
            || self.lod_enabled != prepared.profile.lod
            || self.pipelines.storage_instances != prepared.profile.storage
        {
            return Ok(None);
        }
        crate::production::validate_lod_chain_identities(
            &self.accepted_lod_chains,
            &assets.mesh_lods,
        )
        .map_err(super::super::resources::cpu_lod_error)?;
        if prepared
            .sources
            .terrains
            .values()
            .any(|pair| pair.working_bytes() > self.config.geometry_budget_bytes)
        {
            return Err(invalid("已验证地形来源超过当前Renderer额度"));
        }
        let bytes = prepared.sources.clone_bytes();
        let mut reservation = prepared
            .profile
            .owner
            .budget
            .reserve(bytes)
            .map_err(budget::error)?;
        let directories = prepared.sources.clone();
        let actual = directories.clone_bytes();
        let lease = reservation.lease(actual).map_err(budget::error)?;
        Ok(Some(CpuAssetSourcePlan { directories, lease }))
    }
}
