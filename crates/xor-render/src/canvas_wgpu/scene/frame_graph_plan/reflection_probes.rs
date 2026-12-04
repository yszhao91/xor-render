//! Probe总扩展在所有域后执行；只有实际Reuse可沿用旧passes及同票据缓存。
use super::{SceneFrameGraphPlan, SceneRenderer};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::ResourceLease,
    scene::environment::{EnvironmentFramePlan, EnvironmentProbePlan},
    uploads::ReflectionProbeReplayWrite,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_reflection_probe_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        probes: &EnvironmentProbePlan,
        environment: &EnvironmentFramePlan,
        replay: &[ReflectionProbeReplayWrite],
    ) -> Result<(SceneFrameGraphPlan, Vec<ResourceLease>), CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => {
                return Ok((plan, self.environment.probe_graph_owners().to_vec()));
            }
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        let (layout, owners) =
            self.environment
                .reflection_probe_graph_facts(probes, environment, replay)?;
        let same_owners = self
            .environment
            .probe_graph_owners()
            .iter()
            .zip(&owners)
            .all(|(a, b)| a.same_allocation(b))
            && self.environment.probe_graph_owners().len() == owners.len();
        if matches!(plan, SceneFrameGraphPlan::Reuse)
            && current.reflection_probe_layout().as_ref() == layout.as_ref()
            && same_owners
        {
            return Ok((plan, owners));
        }
        if layout.as_ref() == &Default::default()
            && current.reflection_probe_layout().as_ref() == layout.as_ref()
        {
            return Ok((plan, owners));
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_reflection_probe_resources(config, layout)
            .map(|g| (SceneFrameGraphPlan::Replace(Box::new(g)), owners))
            .map_err(|_| CanvasRenderError::InvalidEnvironment {
                reason: "Probe真实Copy/recipe/Ready资源无法与联合图配对",
            })
    }
    pub(in crate::canvas_wgpu) fn commit_reflection_probe_graph_owners(
        &mut self,
        owners: Vec<ResourceLease>,
    ) {
        self.environment.commit_probe_graph_owners(owners);
    }
}
