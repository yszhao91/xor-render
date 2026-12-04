//! 最后扩展仍重放所有原资源域；替代不存在第二Graph或第二Scene权威。
use super::*;
use std::sync::Arc;
impl super::super::CompiledProductionGraph {
    pub fn with_hlod_cut_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<HlodGraphLayout>,
    ) -> Result<Self, super::super::ProductionGraphError> {
        if !layout.enabled() && !self.hlod.enabled() {
            return Ok(self);
        }
        let (g, m) = self.rebuild_before_occlusion_query(config)?;
        let (g, m) = super::super::occlusion_query::extend_for_spatial_coarse(
            g,
            m,
            &self.occlusion_queries,
        )?;
        let (g, m) = super::super::spatial_coarse::extend_for_hlod(g, m, &self.spatial_coarse)?;
        let (g, m) =
            super::super::reflection_probes::extend_existing(g, m, &self.reflection_probes)?;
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
        self.hlod = layout;
        Ok(self)
    }
    pub fn hlod_layout(&self) -> &Arc<HlodGraphLayout> {
        &self.hlod
    }
}
