//! 与原future LOD资源共同扩图，不从请求布尔伪造已获准消费者。
use super::{
    super::{SceneFrameGraphPlan, SceneRenderer},
    SceneLodPlan,
};
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::Arc;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_terrain_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        lod: &SceneLodPlan,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok(plan),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        let mask = lod
            .params
            .iter()
            .fold(0u32, |mask, (slot, _)| mask | (1 << slot));
        let layout = if mask == 0 {
            None
        } else if let Some(next) = &lod.replacement {
            next.terrain_graph_layout(mask)?
        } else {
            self.lod
                .as_ref()
                .map(|l| l.terrain_graph_layout(mask))
                .transpose()?
                .flatten()
        };
        let layout = layout.unwrap_or_else(Arc::default);
        if current.terrain_layout() == &layout {
            return Ok(plan);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_terrain_resources(config, layout)
            .map(|g| SceneFrameGraphPlan::Replace(Box::new(g)))
            .map_err(|_| super::super::terrain::layout::invalid())
    }
}
