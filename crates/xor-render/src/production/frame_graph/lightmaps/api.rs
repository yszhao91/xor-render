//! Lightmap为最后扩展；完整保全Glass/Sheen/Skin/AO/Local/AST/M2/HISM/HLOD/Probe真实Pass。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph};
impl CompiledProductionGraph {
    pub(crate) fn lightmap_layout(&self) -> &Arc<LightmapGraphLayout> {
        &self.lightmaps
    }
    pub(crate) fn with_lightmap_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<LightmapGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        let (g, m) = self.rebuild_before_occlusion_query(config)?;
        let (g, m) = fg::occlusion_query::extend_for_spatial_coarse(g, m, &self.occlusion_queries)?;
        let (g, m) = fg::spatial_coarse::extend_for_reflection_probes(g, m, &self.spatial_coarse)?;
        let (g, m) = fg::hlod::extend_existing(g, m, &self.hlod)?;
        let (g, m) = fg::reflection_probes::extend_existing(g, m, &self.reflection_probes)?;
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
        self.lightmaps = layout;
        Ok(self)
    }
}
