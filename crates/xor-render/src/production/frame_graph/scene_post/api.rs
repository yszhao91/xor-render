//! 末尾沿原完整重建Owner接入，不复制Glass/Probe/HLOD/Particle扩展或拓扑排序。
use super::*;
use crate::production::frame_graph::CompiledProductionGraph;
use std::sync::Arc;
impl CompiledProductionGraph {
    pub(crate) fn scene_post_layout(&self) -> &Arc<ScenePostGraphLayout> {
        &self.scene_post
    }
    #[cfg(feature = "wgpu-backend")]
    pub(crate) fn with_scene_post_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<ScenePostGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        if layout.enabled()
            && (!self.auxiliary_outputs.enabled()
                || !self
                    .auxiliary_outputs
                    .accesses()
                    .iter()
                    .any(|a| a.role == crate::production::AuxiliaryGraphRole::Depth))
        {
            return Err(ProductionGraphError::InvalidGraph(
                "ScenePost缺真实解析深度producer".into(),
            ));
        }
        self.scene_post = layout;
        let particles = self.particles.clone();
        self.with_particle_resources(config, particles)
    }
}
