//! 原材质缓存消费地形纯计划；普通材质不分配细法线，不建立第二资产目录。
use super::MaterialGpuCache;
use crate::{
    canvas_scene::{CanvasSceneObject, CanvasSceneSnapshot},
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::ResourceBudget,
        scene::{
            mesh::SceneBatch,
            terrain::surface_normals::{
                self as normals, NormalBindingKey, NormalCommit, NormalPlan, NormalRequest,
                NormalSourceKey,
            },
        },
        uploads::FrameUploads,
    },
    production::{RenderMeshAsset, RenderTerrainGridAsset, ResolvedRenderMaterial},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub(in crate::canvas_wgpu::scene) fn binding_key(
    index: usize,
    object: &CanvasSceneObject,
    mesh: Option<&RenderMeshAsset>,
    pair: Option<&RenderTerrainGridAsset>,
    material: &ResolvedRenderMaterial,
) -> Result<Option<NormalBindingKey>, CanvasRenderError> {
    let Some(pair) = pair else {
        return Ok(None);
    };
    let used = material
        .program
        .as_deref()
        .and_then(|p| p.as_graph())
        .is_some_and(normals::requires_fine_normal);
    if !used {
        return Ok(None);
    }
    // 本层仅保证原TerrainSample基础PBR族；不能给尚未接入的扩展族绑定假细法线。
    if material.surface.clearcoat.is_some()
        || material.surface.specular.is_some()
        || material.surface.transmission.is_some()
        || material.surface.volume.is_some()
        || material.surface.anisotropy.is_some()
        || material.surface.sheen.is_some()
        || material.textures.clearcoat.is_some()
        || material.textures.specular.is_some()
        || material.textures.transmission.is_some()
        || material.textures.volume.is_some()
        || material.textures.anisotropy.is_some()
        || material.textures.sheen.is_some()
        || object.lightmap.is_some()
    {
        return Err(invalid());
    }
    let mesh = mesh.ok_or_else(invalid)?;
    Ok(Some(NormalBindingKey {
        object: object.id.clone(),
        scene_index: index,
        source: NormalSourceKey {
            surface_version: normals::SURFACE_VERSION,
            mesh: mesh.key.clone(),
            revision: mesh.revision,
            digest: pair.source().source_digest(),
            size: pair.size().map(f32::to_bits),
        },
    }))
}
impl MaterialGpuCache {
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_terrain_normal_owner(
        &self,
    ) -> Arc<normals::NormalBindingOwner> {
        self.materials
            .values()
            .find_map(|m| m.normal.clone())
            .expect("真实地形法线owner已提交")
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "原同版scene/mesh/grid与设备、GPU/CPU预算显式借入，拒绝隐式来源或新增资产状态"
    )]
    pub(in crate::canvas_wgpu::scene) fn plan_terrain_normals(
        cache: Option<&Self>,
        scene: &CanvasSceneSnapshot,
        batches: &[SceneBatch],
        meshes: &HashMap<String, RenderMeshAsset>,
        terrains: &HashMap<String, RenderTerrainGridAsset>,
        budget: &ResourceBudget,
        texture_budget: &ResourceBudget,
        limits: &wgpu::Limits,
        cpu_limit: u64,
    ) -> Result<NormalPlan, CanvasRenderError> {
        let mut seen = HashSet::new();
        let mut requests = Vec::new();
        for batch in batches {
            let Some(key) = batch.material_key.normal_key() else {
                continue;
            };
            if !seen.insert(key.clone()) {
                continue;
            }
            let object = scene
                .objects
                .get(key.scene_index)
                .filter(|o| o.id == key.object)
                .ok_or_else(invalid)?;
            let mesh = meshes.get(&key.source.mesh).ok_or_else(invalid)?;
            let pair = terrains.get(&key.source.mesh).ok_or_else(invalid)?;
            if binding_key(
                key.scene_index,
                object,
                Some(mesh),
                Some(pair),
                &batch.material,
            )?
            .as_ref()
                != Some(key)
            {
                return Err(invalid());
            }
            let ready = cache.and_then(|c| {
                c.materials.iter().find_map(|(k, m)| {
                    (k.normal_key() == Some(key))
                        .then(|| m.normal.clone())
                        .flatten()
                })
            });
            requests.push(NormalRequest {
                key: key.clone(),
                mesh,
                dimensions: [pair.source().width(), pair.source().height()],
                transform: normals::transform(object, pair.size()),
                ready,
            });
        }
        NormalPlan::plan(requests, budget, texture_budget, limits, cpu_limit)
    }
    /// 参数Delta后只换必要144B与BG；旧已编码帧继续持有旧Uniform与同源纹理。
    pub(in crate::canvas_wgpu::scene) fn apply_terrain_normals(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        commit: NormalCommit,
        uploads: &mut FrameUploads<'_>,
    ) -> u32 {
        let mut created = 0;
        for (key, material) in &mut self.materials {
            let Some(owner) = key.normal_key().and_then(|k| commit.owners.get(k)) else {
                continue;
            };
            if material
                .normal
                .as_ref()
                .is_some_and(|old| Arc::ptr_eq(old, owner))
            {
                continue;
            }
            let parameters = self.parameters.as_ref().map_or_else(
                || material._uniform.as_ref().expect("属性材质已有原Uniform"),
                |p| &p.buffer,
            );
            let (group, leases) = super::bindings::create_binding_with_normal(
                device,
                layout,
                (
                    parameters,
                    &material.sampling,
                    &material.named,
                    key.named_descriptor(),
                ),
                &self.textures,
                &key.textures(),
                self.parameters.is_some(),
                "Xor 地形矩阵局部更新",
                Some(owner),
            );
            material.control_bind_group = None;
            material.bind_group = group;
            material.texture_leases = leases;
            material.normal = Some(owner.clone());
            owner.retain(uploads);
            created += 1;
        }
        self.refresh_terrain_capacity();
        created
    }
    pub(super) fn refresh_terrain_capacity(&mut self) {
        let mut matrices = HashSet::new();
        let mut textures = HashSet::new();
        let mut bytes = 0;
        for (key, material) in &self.materials {
            if let (Some(binding), Some(owner)) = (key.normal_key(), &material.normal) {
                matrices.insert(binding.clone());
                if textures.insert(owner.texture.key.clone()) {
                    bytes += owner.texture.lease.bytes();
                }
            }
        }
        self.terrain_matrix_capacity = matrices.len() as u64 * normals::SURFACE_UNIFORM_BYTES;
        self.terrain_texture_capacity = bytes;
        self.terrain_texture_count = textures.len() as u32;
    }
}
fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneMaterial {
        reason: "地形细法线必须配同源fine mesh/对象与已接入的基础地表材质族",
    }
}
