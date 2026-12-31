#![cfg(test)]
//! 末尾沿原完整重建Owner接入，不复制Glass/Probe/HLOD/Particle扩展或拓扑排序。
use super::*;
use crate::production::frame_graph::CompiledProductionGraph;
use std::sync::Arc;
impl CompiledProductionGraph {
    pub(crate) fn scene_post_layout(&self) -> &Arc<ScenePostGraphLayout> {
        &self.final_resources.scene_post
    }
    #[cfg(feature = "wgpu-backend")]
    pub(crate) fn with_scene_post_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<ScenePostGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        self.final_resources.scene_post = layout;
        self.recompile(config)
    }
}
