//! 权威资产的纯CPU描述与准入后提交；场景对象计划共享待提交的材质/网格描述。
use super::super::{materials::MaterialGpuCache, textures::TextureUpdatePlan};
use super::{SceneRenderer, SceneResourcePlan};
use crate::{
    canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot},
    canvas_wgpu::{uploads::FrameUploads, CanvasRenderError},
    production::{CompiledMaterialLibrary, RenderAssetSnapshot, RenderMeshAsset},
};
use std::collections::HashMap;
mod lightmaps;
mod lod;
pub(in crate::canvas_wgpu::scene) use lod::error as cpu_lod_error;
pub(in crate::canvas_wgpu::scene) use lod::plan_lods as plan_cpu_lods;

/// 计划不触碰现有资源；全部场景与上传容量准入后才能消费。
pub(in crate::canvas_wgpu) struct AssetUploadPlan {
    textures: TextureUpdatePlan,
    cpu_directory_lease: Option<crate::canvas_wgpu::resource_budget::ResourceLease>,
    cpu_timings: super::scene_upload::FullScenePreflightTimings,
    materials: CompiledMaterialLibrary,
    meshes: HashMap<String, RenderMeshAsset>,
    controls: HashMap<String, crate::production::RenderTerrainControlAsset>,
    terrains: HashMap<String, crate::production::RenderTerrainGridAsset>,
    lod_chains: Vec<crate::production::RenderMeshLodChain>,
    resolved_lods: super::super::mesh::ResolvedMeshLods,
    texture_residency: crate::production::MaterialTextureResidencyPolicy,
    texture_encoding: crate::production::MaterialTextureEncodingPolicy,
}

impl AssetUploadPlan {
    pub(in crate::canvas_wgpu) fn physical_graph_plan(
        &self,
    ) -> &super::super::textures::TexturePhysicalGraphPlan {
        self.textures.physical_graph_plan()
    }
    pub(in crate::canvas_wgpu) fn hlod_material_library(&self) -> &CompiledMaterialLibrary {
        &self.materials
    }
    pub(in crate::canvas_wgpu) fn texture_graph_layout(
        &self,
    ) -> &std::sync::Arc<[crate::production::MaterialGraphTexture]> {
        self.textures.residency_directory()
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_graph_layout(
        &self,
    ) -> &std::sync::Arc<[crate::production::MaterialGraphNormalMoment]> {
        self.textures.normal_statistics_directory()
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_enabled(&self) -> bool {
        self.textures.normal_statistics_enabled()
    }
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        self.textures.staging_bytes
    }
}

impl SceneRenderer {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn plan_asset_upload(
        &self,
        assets: &RenderAssetSnapshot,
        device: &wgpu::Device,
        max_chunk: u64,
    ) -> Result<AssetUploadPlan, CanvasRenderError> {
        self.plan_asset_upload_with_rebuild(assets, device, max_chunk, false)
    }

    /// 取消后的权威计划忽略旧资产修订；常驻容量拒绝必须先于任何恢复变更。
    pub(in crate::canvas_wgpu) fn plan_asset_upload_with_rebuild(
        &self,
        assets: &RenderAssetSnapshot,
        device: &wgpu::Device,
        max_chunk: u64,
        rebuild: bool,
    ) -> Result<AssetUploadPlan, CanvasRenderError> {
        let started = web_time::Instant::now();
        let mut qualified = self.reuse_cpu_asset_sources(assets, rebuild)?;
        let (terrains, resolved_lods) = if let Some(source) = &mut qualified {
            (
                std::mem::take(&mut source.directories.terrains),
                std::mem::take(&mut source.directories.resolved_lods),
            )
        } else {
            (
                super::super::terrain::validation::assets(
                    assets,
                    self.config.geometry_budget_bytes,
                )?,
                lod::plan_lods(&self.accepted_lod_chains, assets, self.lod_enabled)?,
            )
        };
        let lod_chains = assets.mesh_lods.clone();
        let asset_validation_ns = super::super::elapsed_ns(started);
        let started = web_time::Instant::now();
        let textures = MaterialGpuCache::plan_assets(
            self.materials.as_ref(),
            assets,
            &super::super::textures::TextureDeviceProfile::from_device(device),
            max_chunk,
            if rebuild {
                super::super::textures::TexturePlanMode::AuthoritativeRebuild
            } else {
                super::super::textures::TexturePlanMode::Normal
            },
            &self.resident_texture_budget,
            super::super::textures::TexturePolicies {
                residency: self.config.material_texture_residency,
                encoding: self.config.material_texture_encoding,
                normal_statistics: self.config.specular_aa
                    == crate::production::SpecularAaMode::GeometricAndTexture,
            },
        )?;
        let asset_textures_ns = super::super::elapsed_ns(started);
        let started = web_time::Instant::now();
        let (materials, controls, meshes, cpu_directory_lease) = if let Some(source) = qualified {
            (
                source.directories.materials,
                source.directories.controls,
                source.directories.meshes,
                Some(source.lease),
            )
        } else {
            (
                CompiledMaterialLibrary::compile(assets),
                super::super::terrain::control::validate_assets(assets)?,
                assets
                    .meshes
                    .iter()
                    .filter(|mesh| mesh.validate().is_ok())
                    .map(|mesh| (mesh.key.clone(), mesh.clone()))
                    .collect(),
                None,
            )
        };
        let asset_directory_ns = super::super::elapsed_ns(started);
        Ok(AssetUploadPlan {
            cpu_directory_lease,
            texture_residency: self.config.material_texture_residency,
            texture_encoding: self.config.material_texture_encoding,
            lod_chains,
            resolved_lods,
            textures,
            materials,
            controls,
            terrains,
            meshes,
            cpu_timings: super::scene_upload::FullScenePreflightTimings {
                asset_validation_ns,
                asset_textures_ns,
                asset_directory_ns,
                ..Default::default()
            },
        })
    }

    /// 新资产对应的场景必须在GPU纹理和当前CPU资产缓存修改前完成完整计划。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn plan_asset_scene_resources(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
        assets: &AssetUploadPlan,
    ) -> Result<SceneResourcePlan, CanvasRenderError> {
        self.plan_full_scene_resources_with_assets(
            device,
            scene,
            gizmo_mode,
            super::super::mesh::SceneMeshAssetView {
                meshes: &assets.meshes,
                terrains: &assets.terrains,
                controls: &assets.controls,
                lods: &assets.resolved_lods,
                max_buffer_size: device.limits().max_buffer_size,
                geometry_page_bytes: self.config.geometry_page_bytes,
                geometry_prepare_limit_bytes: self.config.geometry_budget_bytes,
                lod_enabled: self.lod_enabled,
                cancel: None,
                joint_cpu_limit: None,
            },
            &assets.materials,
            super::SceneResourceBase::Current,
            true,
            Some(super::super::materials::TextureQualityView {
                textures: assets.textures.residency_directory(),
                sampling_metadata: assets.textures.sampling_metadata(),
                mip_provenances: assets.textures.mip_provenances(),
                normal_statistics_flags: assets.textures.normal_statistics_flags(),
            }),
        )
    }

    /// 准入后一次性替换资产缓存；随后的SceneResourcePlan提交不再请求暂存容量。
    pub(in crate::canvas_wgpu) fn update_assets(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        assets: &RenderAssetSnapshot,
        plan: AssetUploadPlan,
    ) {
        self.instance_cache.invalidate();
        self.commit_material_texture_upload(
            device,
            queue,
            encoder,
            uploads,
            assets,
            super::texture_residency::MaterialTextureUploadPlan {
                textures: plan.textures,
                policy: plan.texture_residency,
                encoding: plan.texture_encoding,
            },
        );
        self.cpu_preparation.source_directory_lease = plan.cpu_directory_lease;
        self.material_library = plan.materials;
        self.asset_meshes = plan.meshes;
        self.asset_controls = plan.controls;
        self.asset_terrains = plan.terrains;
        self.accepted_lod_chains = plan.lod_chains;
        self.resolved_mesh_lods = plan.resolved_lods;
    }
}
