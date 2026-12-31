//! 全域末尾扩展，保留玻璃、Sheen、蒙皮、AO与局部影的真实访问。
use super::*;
use crate::production::frame_graph::CompiledProductionGraph;
impl CompiledProductionGraph {
    pub fn texture_streaming_layout(&self) -> &Arc<TextureStreamingGraphLayout> {
        &self.final_resources.texture_streaming
    }
    pub fn with_texture_streaming_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<TextureStreamingGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        if self.scene_msaa != config.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "流送Copy不能改变已获准主图采样配置".into(),
            ));
        }
        self.final_resources.texture_streaming = layout;
        self.recompile(config)
    }
}
