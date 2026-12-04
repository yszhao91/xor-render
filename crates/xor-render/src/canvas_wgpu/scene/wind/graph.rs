//! 图缓存和真实G0保同slab票据；NoRender不清旧owner，也不新增Copy。
use super::ownership::WindFramePlan;
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::ResourceLease,
        scene::{SceneFrameGraphPlan, SceneRenderer},
    },
    production::WindGraphBuffer,
};
impl WindFramePlan {
    pub(in crate::canvas_wgpu::scene) fn graph_lease(&self) -> Option<&ResourceLease> {
        self.lease.as_ref()
    }
    pub(in crate::canvas_wgpu::scene) fn graph_buffer(&self) -> Option<WindGraphBuffer> {
        self.lease.as_ref().map(|l| WindGraphBuffer {
            allocation_id: l.id(),
            logical_bytes: l.bytes(),
            stride: self.stride,
            recipes: self.recipes.len() as u32,
        })
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_wind_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        wind: &WindFramePlan,
    ) -> Result<(SceneFrameGraphPlan, Vec<ResourceLease>), CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok((plan, self.wind.graph_owners.clone())),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        let layout = wind.graph_buffer();
        let owners = wind.graph_lease().cloned().into_iter().collect::<Vec<_>>();
        if current.wind_layout() == layout {
            return Ok((plan, owners));
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        let graph = current
            .clone()
            .with_wind_resources(config, layout)
            .map_err(|_| super::invalid("Wind真实Uniform联合图准入失败"))?;
        Ok((SceneFrameGraphPlan::Replace(Box::new(graph)), owners))
    }
    pub(in crate::canvas_wgpu) fn commit_wind_graph_owners(&mut self, owners: Vec<ResourceLease>) {
        assert!(self.graph.wind_layout().is_none_or(|b| owners.len() == 1
            && owners[0].id() == b.allocation_id
            && owners[0].bytes() == b.logical_bytes));
        self.wind.graph_owners = owners;
    }
}
