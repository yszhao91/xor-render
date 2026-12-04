//! 地形先于最后capture扩展，后续所有域共享rebuild保存其实际范围。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph};
use std::sync::Arc;
impl CompiledProductionGraph {
    pub fn terrain_layout(&self) -> &Arc<TerrainGraphLayout> {
        &self.terrain
    }
    pub fn with_terrain_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<TerrainGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        if self.terrain == layout {
            return Ok(self);
        }
        self.terrain = layout;
        let (g, m) = self.rebuild_before_occlusion_query(config)?;
        let (g, m) = fg::occlusion_query::extend_for_spatial_coarse(g, m, &self.occlusion_queries)?;
        let (g, m) = fg::spatial_coarse::extend_for_reflection_probes(g, m, &self.spatial_coarse)?;
        let (g, m) = fg::hlod::extend_existing(g, m, &self.hlod)?;
        let (g, m) = fg::reflection_probes::extend_existing(g, m, &self.reflection_probes)?;
        let (g, m) = fg::lightmaps::extend_existing(g, m, &self.lightmaps)?;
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
        Ok(self)
    }
}
