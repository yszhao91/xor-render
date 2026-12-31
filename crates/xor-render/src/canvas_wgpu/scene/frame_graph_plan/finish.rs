//! 普通帧和取消恢复共用末段。收齐本帧全部目录及其租约后再决定复用或重建。
use super::super::{
    cloud_volume::CloudPlan, shelter::ShelterPlan, textures::lightmaps, AuthorPostPlan,
    EnvironmentFramePlan, EnvironmentProbePlan, HlodFramePlan, LightmapGpuPlan, ParticleFramePlan,
    SceneRenderer, TextureStreamingPlan, WindFramePlan,
};
use super::SceneFrameGraphPlan;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, uploads::FrameUploads, views::FrameViewsPlan, CanvasRenderError,
};
use crate::production::{FinalGraphResources, MeshLodGraphState, ProductionPass};

pub(in crate::canvas_wgpu) struct FinalGraphInputs<'a> {
    pub streaming: &'a TextureStreamingPlan,
    pub hlod: &'a HlodFramePlan,
    pub wind: &'a WindFramePlan,
    pub shelter: &'a ShelterPlan,
    pub cloud: &'a CloudPlan,
    pub particles: &'a ParticleFramePlan,
    pub post: &'a AuthorPostPlan,
    pub views: &'a FrameViewsPlan,
}

/// 票据不进纯数据图。失败时随候选释放，只有真正提交的视图才接管这一组分配。
#[derive(Default)]
pub(in crate::canvas_wgpu) struct GraphOwners {
    streaming: Vec<ResourceLease>,
    probes: Vec<ResourceLease>,
    lightmaps: Vec<ResourceLease>,
    wind: Vec<ResourceLease>,
}

fn same_allocations(old: &[ResourceLease], new: &[ResourceLease]) -> bool {
    old.len() == new.len() && old.iter().zip(new).all(|(a, b)| a.same_allocation(b))
}

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn finish_scene_graph(
        &self,
        plan: SceneFrameGraphPlan,
        uploads: &FrameUploads<'_>,
        inputs: FinalGraphInputs<'_>,
        probes: &EnvironmentProbePlan,
        environment: &EnvironmentFramePlan,
        future: Option<&LightmapGpuPlan>,
    ) -> Result<(SceneFrameGraphPlan, GraphOwners), CanvasRenderError> {
        let current = match &plan {
            // 不渲染时两个提交入口都不会替换已提交图及其持有的租约。
            SceneFrameGraphPlan::NoRender => return Ok((plan, GraphOwners::default())),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g.as_ref(),
        };
        let old = current.final_resources();
        debug_assert_eq!(
            inputs.streaming.stats().new_padded_copy_bytes,
            inputs.streaming.padded_copy_bytes()
        );
        let (texture_streaming, streaming) = self.streaming_graph_resources(
            inputs.streaming,
            &uploads.pending_material_texture_replay_graph_writes(),
        )?;
        let (reflection_probes, probe_owners) = self.environment.reflection_probe_graph_facts(
            probes,
            environment,
            &uploads.pending_reflection_probe_replay_graph_writes(),
        )?;
        let cache = self.lightmap_cache();
        let replay = uploads.pending_lightmap_replay_graph_writes();
        let (lightmaps, lightmap_owners) = if future.is_none() && replay.is_empty() {
            cache.map_or_else(
                || (Default::default(), Vec::new()),
                |c| (c.graph_layout.clone(), c.sample_owners.clone()),
            )
        } else {
            lightmaps::graph::facts(cache, future, &replay)?
        };
        let owners = GraphOwners {
            streaming,
            probes: probe_owners,
            lightmaps: lightmap_owners,
            wind: inputs.wind.graph_lease().cloned().into_iter().collect(),
        };
        let resources = FinalGraphResources {
            texture_streaming,
            reflection_probes,
            lightmaps,
            hlod: inputs.hlod.graph_layout().clone(),
            wind: inputs.wind.graph_buffer(),
            cloud_volume: self.cloud_graph_allocation(inputs.cloud),
            shelter: inputs.shelter.allocation(&self.pipelines),
            particles: if !inputs.particles.needs_program() && old.particles.emitters.is_empty() {
                old.particles.clone()
            } else {
                inputs.particles.graph_layout()
            },
            scene_post: if !inputs.post.enabled() && !old.scene_post.enabled() {
                old.scene_post.clone()
            } else {
                inputs.post.graph_layout(inputs.views)?
            },
        };
        // 相同数字 ID 不能替代同一次分配。目录和实际读者都匹配才允许跳过装配。
        if old == &resources
            && same_allocations(&self.texture_streaming_graph_owners, &owners.streaming)
            && same_allocations(self.environment.probe_graph_owners(), &owners.probes)
            && same_allocations(&self.wind.graph_owners, &owners.wind)
            && same_allocations(
                cache.map_or(&[], |c| c.graph_owners.as_slice()),
                &owners.lightmaps,
            )
            && current.passes().contains(&ProductionPass::AuthorScenePost) == inputs.post.enabled()
        {
            return Ok((plan, owners));
        }
        let mut config = self.config;
        config.gpu_visibility =
            self.visibility.is_some() || current.mesh_lod_state() == MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        // 已经由前段构造的私有候选直接移交，只有从已发布图开始修改时才克隆。
        let graph = match plan {
            SceneFrameGraphPlan::Replace(g) => *g,
            SceneFrameGraphPlan::Reuse => self.graph.clone(),
            SceneFrameGraphPlan::NoRender => unreachable!(),
        };
        let graph = graph.with_final_resources(config, resources).map_err(|e| {
            CanvasRenderError::ProgramPreparationFailed {
                stage: "流送与场景资源联合帧图",
                reason: e.to_string(),
            }
        })?;
        Ok((SceneFrameGraphPlan::Replace(Box::new(graph)), owners))
    }

    pub(in crate::canvas_wgpu) fn commit_graph_owners(&mut self, owners: GraphOwners) {
        self.commit_wind_graph_owners(owners.wind);
        self.commit_lightmap_graph_owners(owners.lightmaps);
        self.commit_reflection_probe_graph_owners(owners.probes);
        self.commit_texture_streaming_graph_owners(owners.streaming);
    }
}
