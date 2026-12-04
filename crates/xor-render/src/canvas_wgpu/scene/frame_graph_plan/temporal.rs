//! 末尾接入同次获准的实际Temporal资源；保留原联合图所有消费者能力。
use super::{SceneFrameGraphPlan, SceneRenderer};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{MeshLodGraphState, TemporalColorGraphSources},
};

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_temporal_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        temporal: &super::super::temporal::SceneTemporalPlan,
        sources: Option<TemporalColorGraphSources>,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let graph = match plan {
            SceneFrameGraphPlan::NoRender => return Ok(SceneFrameGraphPlan::NoRender),
            SceneFrameGraphPlan::Reuse
                if self.graph.temporal_layout() == temporal.graph_layout()
                    && self.graph.temporal_color_layout() == temporal.color_graph_layout()
                    && self.graph.temporal_color_sources() == sources =>
            {
                return Ok(SceneFrameGraphPlan::Reuse);
            }
            SceneFrameGraphPlan::Reuse => Box::new(self.graph.clone()),
            SceneFrameGraphPlan::Replace(graph) => graph,
        };
        // 与原联合编译使用相同的实际设备/producer能力，不能凭配置制造未启用Pass。
        let mut config = self.config;
        config.gpu_visibility =
            self.visibility.is_some() || graph.mesh_lod_state() == MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        (*graph)
            .with_temporal_resources(config, temporal.graph_layout().clone())
            .and_then(|graph| {
                graph.with_temporal_color_resources(
                    config,
                    temporal.color_graph_layout().clone(),
                    sources,
                )
            })
            .map(|graph| SceneFrameGraphPlan::Replace(Box::new(graph)))
            .map_err(|error| CanvasRenderError::ProgramPreparationFailed {
                stage: "完整联合Temporal帧图",
                reason: error.to_string(),
            })
    }
}
