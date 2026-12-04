//! 本次冷来源/资格候选；GPU和proof均在原程序/上传joint准入后单次发布。
use super::LightmapReceiverPlan;
use crate::canvas_wgpu::scene::textures::LightmapGpuPlan;
pub(in crate::canvas_wgpu) struct LightmapFramePlan {
    pub receivers: Option<LightmapReceiverPlan>,
    pub gpu: Option<LightmapGpuPlan>,
    pub source: Option<xor_asset::LightmapBakeSourceProof>,
}
impl LightmapFramePlan {
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        self.gpu.as_ref().map_or(0, LightmapGpuPlan::staging_bytes)
    }
}
