//! 原Scene/TextureCache同权威窄桥；父normal/recovery负责同joint准入及最后原子发布。
use super::LightmapReceiverPlan;
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::ResourceLease,
        scene::{
            SceneFrameGraphPlan, SceneRenderer,
            textures::{LightmapGpuPlan, TexturePlanMode, lightmaps},
        },
        uploads::{FrameUploads, LightmapReplayWrite},
    },
    production::RenderAssetSnapshot,
};
impl SceneRenderer {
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
            self.materials.as_ref().map(|m| &m.textures.lightmaps),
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
    /// 最后Graph扩展保全HLOD+Probe，取消帧目标从begin之后的原journal facts借入。
    pub(in crate::canvas_wgpu) fn plan_lightmap_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        future: Option<&LightmapGpuPlan>,
        replay: &[LightmapReplayWrite],
    ) -> Result<(SceneFrameGraphPlan, Vec<ResourceLease>), CanvasRenderError> {
        let cache = self.materials.as_ref().map(|m| &m.textures.lightmaps);
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => {
                return Ok((
                    plan,
                    cache.map_or_else(Vec::new, |c| c.graph_owners.clone()),
                ));
            }
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        let (layout, owners) = if future.is_none() && replay.is_empty() {
            cache.map_or_else(
                || (Default::default(), Vec::new()),
                |c| (c.graph_layout.clone(), c.sample_owners.clone()),
            )
        } else {
            lightmaps::graph::facts(cache, future, replay)?
        };
        let same = cache.is_some_and(|c| {
            c.graph_owners.len() == owners.len()
                && c.graph_owners
                    .iter()
                    .zip(&owners)
                    .all(|(a, b)| a.same_allocation(b))
        });
        if current.lightmap_layout().as_ref() == layout.as_ref() && (same || owners.is_empty()) {
            return Ok((plan, owners));
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_lightmap_resources(config, layout)
            .map(|g| (SceneFrameGraphPlan::Replace(Box::new(g)), owners))
            .map_err(|_| CanvasRenderError::InvalidTextureResidency {
                texture_key: "<static-lightmap-graph>".into(),
                reason: "Lightmap同版图/paid owner失配",
            })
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
