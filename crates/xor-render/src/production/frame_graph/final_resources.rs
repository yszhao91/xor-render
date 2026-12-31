//! 同帧流送和场景资源在最后一次编译前共同确定。这里只存目录，设备租约归 Canvas。
use super::*;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FinalGraphResources {
    pub wind: Option<WindGraphBuffer>,
    pub shelter: Option<(u64, u64)>,
    pub cloud_volume: Option<u64>,
    pub particles: Arc<ParticleGraphLayout>,
    pub lightmaps: Arc<LightmapGraphLayout>,
    pub hlod: Arc<HlodGraphLayout>,
    pub reflection_probes: Arc<ReflectionProbeGraphLayout>,
    pub texture_streaming: Arc<TextureStreamingGraphLayout>,
    pub scene_post: Arc<ScenePostGraphLayout>,
}

#[cfg(feature = "wgpu-backend")]
impl CompiledProductionGraph {
    pub(crate) fn final_resources(&self) -> &FinalGraphResources {
        &self.final_resources
    }

    /// 所有目录均来自同一候选帧。联合验证失败只丢弃候选，已提交图和票据不变。
    pub(crate) fn with_final_resources(
        mut self,
        config: ProductionRendererConfig,
        resources: FinalGraphResources,
    ) -> Result<Self, ProductionGraphError> {
        if let Some(wind) = resources.wind {
            wind.validate()?;
        }
        self.final_resources = resources;
        self.recompile(config)
    }
}
