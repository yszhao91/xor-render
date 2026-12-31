//! 地形先于最后capture扩展，后续所有域共享rebuild保存其实际范围。
use super::*;
use crate::production::frame_graph::CompiledProductionGraph;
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
        self.recompile(config)
    }
}
