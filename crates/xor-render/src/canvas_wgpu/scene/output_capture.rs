//! 输出复用原收费句柄及同帧图，不允许公开另造无限预算。
use super::SceneRenderer;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn capture_resource_budget(
        &self,
    ) -> crate::canvas_wgpu::resource_budget::ResourceBudget {
        self.target_budget.clone()
    }
    pub(in crate::canvas_wgpu) fn capture_graph_source(
        &self,
    ) -> (
        &crate::production::CompiledProductionGraph,
        crate::production::ProductionRendererConfig,
    ) {
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || self.graph.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        (&self.graph, config)
    }
}
