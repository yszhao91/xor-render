//! 原Scene/TextureCache同权威窄桥；父normal/recovery负责同joint准入及最后原子发布。
use super::LightmapReceiverPlan;
use crate::{
    canvas_wgpu::{
        resource_budget::ResourceLease,
        scene::{
            textures::{lightmaps, LightmapGpuPlan, TexturePlanMode},
            SceneRenderer,
        },
        uploads::FrameUploads,
        CanvasRenderError,
    },
    production::RenderAssetSnapshot,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn lightmap_cache(
        &self,
    ) -> Option<&lightmaps::LightmapCache> {
        self.materials.as_ref().map(|m| &m.textures.lightmaps)
    }
    /// 调用方先装配未来真实mesh并filter_actual_mesh，才确定新Lightmap对象/图预算。
    pub(in crate::canvas_wgpu) fn plan_lightmap_textures(
        &self,
        device: &wgpu::Device,
        assets: &RenderAssetSnapshot,
        receivers: &LightmapReceiverPlan,
        mode: TexturePlanMode,
        max_chunk: u64,
    ) -> Result<LightmapGpuPlan, CanvasRenderError> {
        LightmapGpuPlan::new(
            self.lightmap_cache(),
            assets,
            receivers,
            mode,
            &self.resident_texture_budget,
            &device.limits(),
            max_chunk,
        )
    }
    /// 真Copy随原encoder/日志；禁止在NoRender调用，也不另创建队列或提交。
    pub(in crate::canvas_wgpu) fn commit_lightmap_textures(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: LightmapGpuPlan,
    ) {
        self.materials
            .as_mut()
            .expect("共同资产seed已提交")
            .textures
            .lightmaps
            .commit(device, encoder, uploads, plan);
    }
    pub(in crate::canvas_wgpu::scene) fn prepare_deferred_lightmaps(
        &mut self,
        device: &wgpu::Device,
    ) -> u32 {
        self.materials
            .as_mut()
            .map_or(0, |m| m.prepare_deferred_lightmaps(device, &self.pipelines))
    }
    /// 图真正发布后移交同一凭证；NoRender不得清旧图owner。
    pub(in crate::canvas_wgpu) fn commit_lightmap_graph_owners(
        &mut self,
        owners: Vec<ResourceLease>,
    ) {
        if let Some(m) = &mut self.materials {
            let layout = self.graph.lightmap_layout();
            let samples = layout.samples.to_vec();
            let sample_owners = owners
                .iter()
                .filter(|o| samples.iter().any(|s| s.allocation_id == o.id()))
                .cloned()
                .collect();
            m.textures.lightmaps.graph_layout = std::sync::Arc::new(
                crate::production::LightmapGraphLayout::new(Vec::new(), samples)
                    .expect("同发布图的只读目录"),
            );
            m.textures.lightmaps.sample_owners = sample_owners;
            m.textures.lightmaps.graph_owners = owners;
        } else {
            assert!(owners.is_empty());
        }
    }
}
