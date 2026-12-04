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
        let (g, m) = self.rebuild_before_occlusion_query(config)?;
        let (g, m) = super::super::occlusion_query::extend_for_spatial_coarse(
            g,
            m,
            &self.occlusion_queries,
        )?;
        let (g, m) = super::access::extend(g, m, &layout)?;
        self.passes = g
            .topological_sort()
            .map_err(|e| super::super::ProductionGraphError::InvalidGraph(e.to_string()))?
            .into_iter()
            .map(|id| {
                m.iter()
                    .find_map(|(i, k)| (*i == id).then_some(*k))
                    .ok_or(super::super::ProductionGraphError::UnknownPass(id))
            })
            .collect::<Result<_, _>>()?;
        self.spatial_coarse = layout;
        Ok(self)
    }
    pub fn spatial_coarse_layout(&self) -> &Arc<SpatialCoarseGraphLayout> {
        &self.spatial_coarse
    }
}
