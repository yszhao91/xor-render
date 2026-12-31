//! Glass之后、Skin/AO之前插入Charlie；重建必须保留全部已准入域。
use super::*;
use crate::production::frame_graph::{CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;
impl CompiledProductionGraph {
    pub(crate) fn sheen_layout(&self) -> &Arc<SheenGraphLayout> {
        &self.sheen
    }
    pub(crate) fn with_sheen_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<SheenGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        super::validation::validate(&layout)?;
        self.sheen = layout;
        self.recompile(config)
    }
}
