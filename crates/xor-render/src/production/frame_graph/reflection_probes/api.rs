//! 最后重建扩展保原Glass→Sheen→Skin→AO→Local→AST→M2→HISM，不退回基础图。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;
impl CompiledProductionGraph {
    pub(crate) fn reflection_probe_layout(&self) -> &Arc<ReflectionProbeGraphLayout> {
        &self.reflection_probes
    }
    pub(crate) fn with_reflection_probe_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<ReflectionProbeGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        let (g, m) = self.rebuild_before_occlusion_query(config)?;
        let (g, m) = fg::occlusion_query::extend_for_spatial_coarse(g, m, &self.occlusion_queries)?;
        let (g, m) = fg::spatial_coarse::extend_for_reflection_probes(g, m, &self.spatial_coarse)?;
        let (g, m) = fg::hlod::extend_existing(g, m, &self.hlod)?;
        let (g, m) = super::access::extend(g, m, &layout)?;
        self.passes = g
            .topological_sort()
            .map_err(|e| ProductionGraphError::InvalidGraph(e.to_string()))?
            .into_iter()
            .map(|id| {
                m.iter()
                    .find_map(|(i, k)| (*i == id).then_some(*k))
                    .ok_or(ProductionGraphError::UnknownPass(id))
            })
            .collect::<Result<_, _>>()?;
        self.reflection_probes = layout;
        Ok(self)
    }
}
