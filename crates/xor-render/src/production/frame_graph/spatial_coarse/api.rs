//! 联合图最后扩展，保M2/AST/morph/AO所有真实源而非回旧图。
use super::*;
use std::sync::Arc;
impl super::super::CompiledProductionGraph {
    pub fn with_spatial_coarse(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<SpatialCoarseGraphLayout>,
    ) -> Result<Self, super::super::ProductionGraphError> {
        if !layout.enabled() && !self.spatial_coarse.enabled() {
            return Ok(self);
        }
        if layout.enabled()
            && (!config.gpu_visibility
                || !config.gpu_spatial_visibility
                || config.spatial_maintenance
                    != crate::production::SpatialMaintenanceMode::Incremental)
        {
            return Err(super::super::ProductionGraphError::InvalidGraph(
                "CPU root目录缺真实HISM消费者".into(),
            ));
        }
        self.spatial_coarse = layout;
        self.recompile(config)
    }
    pub fn spatial_coarse_layout(&self) -> &Arc<SpatialCoarseGraphLayout> {
        &self.spatial_coarse
    }
}
