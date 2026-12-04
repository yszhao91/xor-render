//! 最后联合真实玻璃附件、度量与采样资源，不丢弃既有图域。
use super::{SceneFrameGraphPlan, SceneRenderer};
use crate::{canvas_wgpu::CanvasRenderError, production::GlassGraphSources};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_glass_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        glass: &super::super::glass::GlassFramePlan,
        sources: Option<GlassGraphSources>,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok(plan),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        if current.glass_layout().as_ref() == glass.graph_layout().as_ref()
            && current.glass_sources() == sources
        {
            return Ok(plan);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_glass_resources(config, glass.graph_layout().clone(), sources)
            .map(|v| SceneFrameGraphPlan::Replace(Box::new(v)))
            .map_err(|_| super::super::glass::budget::invalid("玻璃联合帧图无法在业务提交前获准"))
    }
}
