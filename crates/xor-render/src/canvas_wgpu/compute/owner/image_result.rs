use super::ReadbackData;
use crate::canvas_wgpu::compute::ComputeTextureFormat;
use std::sync::Arc;
/// 字节为tight texel rows，不含GPU pitch；只保CPU结果凭证，不牵留GPU纹理。
pub struct ComputeReadbackTexture {
    pub(in crate::canvas_wgpu::compute) slot: u32,
    pub(in crate::canvas_wgpu::compute) mip: u32,
    pub(in crate::canvas_wgpu::compute) origin: [u32; 3],
    pub(in crate::canvas_wgpu::compute) extent: [u32; 3],
    pub(in crate::canvas_wgpu::compute) format: ComputeTextureFormat,
    pub(in crate::canvas_wgpu::compute) range: std::ops::Range<usize>,
    pub(in crate::canvas_wgpu::compute) data: Option<Arc<ReadbackData>>,
}
impl ComputeReadbackTexture {
    pub fn slot(&self) -> u32 {
        self.slot
    }
    pub fn mip(&self) -> u32 {
        self.mip
    }
    pub fn origin(&self) -> [u32; 3] {
        self.origin
    }
    pub fn extent(&self) -> [u32; 3] {
        self.extent
    }
    pub fn format(&self) -> ComputeTextureFormat {
        self.format
    }
    pub fn bytes(&self) -> &[u8] {
        &self.data.as_ref().expect("完成后才暴露纹理结果").bytes[self.range.clone()]
    }
}
