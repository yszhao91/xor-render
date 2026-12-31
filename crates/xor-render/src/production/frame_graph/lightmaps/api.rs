//! Lightmap为最后扩展；完整保全Glass/Sheen/Skin/AO/Local/AST/M2/HISM/HLOD/Probe真实Pass。
use super::*;
use crate::production::frame_graph::CompiledProductionGraph;
impl CompiledProductionGraph {
    pub(crate) fn lightmap_layout(&self) -> &Arc<LightmapGraphLayout> {
        &self.final_resources.lightmaps
    }
    #[cfg(test)]
    pub(crate) fn with_lightmap_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<LightmapGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        self.final_resources.lightmaps = layout;
        self.recompile(config)
    }
}
