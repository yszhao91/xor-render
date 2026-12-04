//! 虚拟mip尺寸和物理块payload同源；BC末层1×1仍占完整16B块。
use crate::canvas_wgpu::{CanvasRenderError, uploads::TextureBlockLayout};

pub(in crate::canvas_wgpu::scene) struct MipUploadPlan {
    pub(in crate::canvas_wgpu::scene) extent: [u32; 2],
    pub(in crate::canvas_wgpu::scene) stride: u32,
    pub(in crate::canvas_wgpu::scene) logical_bytes: u64,
    pub(in crate::canvas_wgpu::scene) padded_bytes: u64,
    pub(in crate::canvas_wgpu::scene) last_row_span: u64,
    pub(in crate::canvas_wgpu::scene) staging_bytes: u64,
}
impl MipUploadPlan {
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn new(
        base: [u32; 2],
        level: u32,
        payload_len: u64,
        limits: &wgpu::Limits,
        max_chunk: u64,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_format(
            base,
            level,
            payload_len,
            limits,
            max_chunk,
            wgpu::TextureFormat::Rgba8Unorm,
        )
    }
    /// CPU预准入先完整校验块行；上传提交只消费此计划，不隐式增加暂存额度。
    pub(in crate::canvas_wgpu::scene) fn new_with_format(
        base: [u32; 2],
        level: u32,
        payload_len: u64,
        limits: &wgpu::Limits,
        max_chunk: u64,
        format: wgpu::TextureFormat,
    ) -> Result<Self, CanvasRenderError> {
        let invalid = |reason| CanvasRenderError::InvalidSceneMaterial { reason };
        if base.contains(&0) {
            return Err(invalid("纹理尺寸不能为零"));
        }
        let largest = base[0].max(base[1]);
        if largest > limits.max_texture_dimension_2d {
            return Err(invalid("纹理超过设备D2尺寸上限"));
        }
        if level >= u32::BITS - largest.leading_zeros() {
            return Err(invalid("纹理mip层超出第零层尺寸允许的范围"));
        }
        let blocks =
            TextureBlockLayout::for_format(format).ok_or(invalid("纹理上传格式不受支持"))?;
        let extent = [(base[0] >> level).max(1), (base[1] >> level).max(1)];
        let overflow = || invalid("纹理块行字节算术溢出");
        let row_bytes = blocks.row_bytes(extent).ok_or_else(overflow)?;
        let logical_bytes = blocks.logical_bytes(extent).ok_or_else(overflow)?;
        blocks.physical_extent(extent).ok_or_else(overflow)?;
        if payload_len != logical_bytes {
            return Err(invalid("纹理payload与实际mip块布局不一致"));
        }
        let (stride, padded_bytes, last_row_span, staging_bytes) =
            super::staging::plan(row_bytes, blocks.rows(extent), limits, max_chunk)?;
        Ok(Self {
            extent,
            stride,
            logical_bytes,
            padded_bytes,
            last_row_span,
            staging_bytes,
        })
    }
}
