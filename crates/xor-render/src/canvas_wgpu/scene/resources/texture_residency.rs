//! 仅材质纹理驻留的事务；不编译网格资产、不失效实例来源和空间目录。
use super::super::{materials::MaterialGpuCache, textures::TextureUpdatePlan};
use super::SceneRenderer;
use crate::{
    canvas_wgpu::{uploads::FrameUploads, CanvasRenderError},
    production::{MaterialTextureResidencyPolicy, RenderAssetSnapshot},
};

/// 未来纹理及其修正采样来自同一次纯计划；只有联合准入成功后提交。
pub(in crate::canvas_wgpu) struct MaterialTextureUploadPlan {
    pub(super) textures: TextureUpdatePlan,
    pub(super) policy: MaterialTextureResidencyPolicy,
    pub(super) encoding: crate::production::MaterialTextureEncodingPolicy,
}

impl MaterialTextureUploadPlan {
    pub(in crate::canvas_wgpu) fn physical_graph_plan(
        &self,
    ) -> &super::super::textures::TexturePhysicalGraphPlan {
        self.textures.physical_graph_plan()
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
    pub(in crate::canvas_wgpu) fn quality_view(
        &self,
    ) -> super::super::materials::TextureQualityView<'_> {
        super::super::materials::TextureQualityView {
            textures: self.textures.residency_directory(),
            sampling_metadata: self.textures.sampling_metadata(),
            mip_provenances: self.textures.mip_provenances(),
            normal_statistics_flags: self.textures.normal_statistics_flags(),
        }
    }
}

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_material_texture_upload(
        &self,
        assets: &RenderAssetSnapshot,
        device: &wgpu::Device,
        max_chunk: u64,
    ) -> Result<MaterialTextureUploadPlan, CanvasRenderError> {
        Ok(MaterialTextureUploadPlan {
            textures: MaterialGpuCache::plan_assets(
                self.materials.as_ref(),
                assets,
                &super::super::textures::TextureDeviceProfile::from_device(device),
                max_chunk,
                super::super::textures::TexturePlanMode::Normal,
                &self.resident_texture_budget,
                super::super::textures::TexturePolicies {
                    residency: self.config.material_texture_residency,
                    encoding: self.config.material_texture_encoding,
                    normal_statistics: self.config.specular_aa
                        == crate::production::SpecularAaMode::GeometricAndTexture,
                },
            )?,
            policy: self.config.material_texture_residency,
            encoding: self.config.material_texture_encoding,
        })
    }

    /// 编码前已完成所有域的准入；交换纹理只清材质绑定，保留几何和对象缓存。
    pub(in crate::canvas_wgpu) fn commit_material_texture_upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        assets: &RenderAssetSnapshot,
        mut plan: MaterialTextureUploadPlan,
    ) {
        if self.materials.is_none() {
            self.materials = Some(MaterialGpuCache::new_admitted(
                device,
                queue,
                &mut plan.textures,
            ));
        }
        self.materials
            .as_mut()
            .expect("材质基线已准入")
            .synchronize_assets(device, encoder, uploads, assets, plan.textures);
        self.accepted_material_texture_residency = plan.policy;
        self.accepted_material_texture_encoding = plan.encoding;
    }
}
