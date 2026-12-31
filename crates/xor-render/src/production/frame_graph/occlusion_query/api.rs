//! 最后扩展实际M2目录，只有同版M1和间接可见消费者才能准入。
use super::*;
use crate::production::frame_graph::{
    CompiledProductionGraph, OcclusionGraphState, ProductionGraphError,
};
impl CompiledProductionGraph {
    pub fn with_occlusion_queries(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<OcclusionQueryGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        if config.scene_msaa != self.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "M2不能改变主图采样数".into(),
            ));
        }
        if !layout.enabled() && !self.occlusion_queries.enabled() {
            return Ok(self);
        }
        if layout.enabled() {
            let OcclusionGraphState::Render { view_count, .. } = self.occlusion else {
                return Err(ProductionGraphError::InvalidGraph("M2缺同帧M1".into()));
            };
            if !config.gpu_occlusion_culling
                || layout
                    .views
                    .iter()
                    .any(|v| v.producer_ordinal as usize >= view_count)
            {
                return Err(ProductionGraphError::InvalidGraph(
                    "M2真实source ordinal或开关不一致".into(),
                ));
            }
        }
        let (g, m) = self.rebuild_before_occlusion_query(config)?;
        let (g, m) = super::access::extend(g, m, &layout)?;
        self.passes = super::super::compilation::ordered_passes(&g, &m)?;
        self.occlusion_queries = layout;
        Ok(self)
    }
    pub fn occlusion_query_layout(&self) -> &Arc<OcclusionQueryGraphLayout> {
        &self.occlusion_queries
    }
}
