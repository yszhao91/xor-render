#![cfg(test)]
//! 最后重建扩展保原Glass→Sheen→Skin→AO→Local→AST→M2→HISM，不退回基础图。
use super::*;
use crate::production::frame_graph::{CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;
impl CompiledProductionGraph {
    pub(crate) fn reflection_probe_layout(&self) -> &Arc<ReflectionProbeGraphLayout> {
        &self.final_resources.reflection_probes
    }
    pub(crate) fn with_reflection_probe_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<ReflectionProbeGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        self.final_resources.reflection_probes = layout;
        self.recompile(config)
    }
}
