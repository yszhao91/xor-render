#![cfg(test)]
//! 最后扩展完整已获准图；原Shadow/Skin/HLOD/GI/Probe/TAA依赖全部保留。
use super::*;
use crate::production::frame_graph::CompiledProductionGraph;
impl CompiledProductionGraph {
    pub(crate) fn particle_layout(&self) -> &Arc<ParticleGraphLayout> {
        &self.final_resources.particles
    }
    pub(crate) fn with_particle_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<ParticleGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        self.final_resources.particles = layout;
        self.recompile(config)
    }
}
