//! 仅跨测试域观察真实active输出，私有配对owner保持至最后观察句柄退出。
use super::{scene::EnvironmentTestOutputs, WgpuCanvasRenderer};

#[derive(Clone, Debug)]
pub(crate) struct EnvironmentPreparationGpuOutputs {
    pub diffuse: wgpu::Texture,
    pub prefilter: wgpu::Texture,
    pub dfg: wgpu::Texture,
    pub diffuse_size: u32,
    pub prefilter_size: u32,
    pub prefilter_mip_count: u32,
    pub dfg_size: u32,
    // 真实texture/buffer和同allocation lease一起克隆；不改变生产可见API。
    _owners: EnvironmentTestOutputs,
}

impl WgpuCanvasRenderer {
    /// 仅用于拒绝事务观察；共享源克隆仍持真实HOST票据，观察者退出后才能退休。
    pub(crate) fn test_prepared_environment_input_snapshot(
        &self,
    ) -> (
        Vec<crate::production::RenderEnvironmentAsset>,
        u64,
        [bool; 5],
    ) {
        (
            self.asset_snapshot.environments.clone(),
            self.scene_revision,
            [
                self.scene_dirty,
                self.lighting_dirty,
                self.assets_dirty,
                self.environment_source_dirty,
                self.environment_params_dirty,
            ],
        )
    }

    pub(crate) fn test_prepared_environment_outputs(
        &self,
    ) -> Option<EnvironmentPreparationGpuOutputs> {
        let owners = self.scene.test_prepared_environment_outputs()?;
        Some(EnvironmentPreparationGpuOutputs {
            diffuse: owners.diffuse.texture.clone(),
            prefilter: owners.prefilter.texture.clone(),
            dfg: owners.dfg.texture.clone(),
            diffuse_size: owners.diffuse_size,
            prefilter_size: owners.prefilter_size,
            prefilter_mip_count: owners.prefilter_mip_count,
            dfg_size: owners.dfg_size,
            _owners: owners,
        })
    }
}
