//! 最后扩展仍重放所有原资源域；替代不存在第二Graph或第二Scene权威。
use super::*;
use std::sync::Arc;
impl super::super::CompiledProductionGraph {
    pub fn with_hlod_cut_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<HlodGraphLayout>,
    ) -> Result<Self, super::super::ProductionGraphError> {
        if !layout.enabled() && !self.final_resources.hlod.enabled() {
            return Ok(self);
        }
        self.final_resources.hlod = layout;
        self.recompile(config)
    }
    pub fn hlod_layout(&self) -> &Arc<HlodGraphLayout> {
        &self.final_resources.hlod
    }
}
