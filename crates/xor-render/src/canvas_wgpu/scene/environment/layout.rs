//! 每实际Texture的完整mip容量；字节不是驱动VRAM。
use super::capabilities::EnvironmentCapabilities;
use crate::canvas_wgpu::CanvasRenderError;

pub(super) const PREFILTER_SIZE: u32 = 256;
pub(super) const PREFILTER_MIPS: u32 = 9;
pub(super) const DIFFUSE_SIZE: u32 = 32;
pub(super) const DFG_SIZE: u32 = 128;
pub(super) const BANK_BYTES: u64 = 120;
pub(super) const PROJECTION_SIZE: u32 = 32;
pub(super) const PROJECTION_SAMPLES: u32 = 6 * PROJECTION_SIZE * PROJECTION_SIZE;

#[derive(Clone, Debug)]
pub(super) struct EnvironmentLayout {
    pub source_extent: [u32; 2],
    pub source_cube_size: u32,
    pub source_mip_count: u32,
    pub panorama_bytes: u64,
    pub source_cube_bytes: u64,
    pub projection_radiance_bytes: u64,
    pub projection_directions_bytes: u64,
    pub diffuse_bytes: u64,
    pub prefilter_bytes: u64,
    pub dfg_bytes: u64,
}

pub(super) fn capacity_overflow() -> CanvasRenderError {
    CanvasRenderError::EnvironmentCapacityOverflow
}

pub(super) fn texture_bytes(
    extent: [u32; 2],
    layers: u32,
    levels: u32,
) -> Result<u64, CanvasRenderError> {
    texture_bytes_with_texel_size(extent, layers, levels, 8)
}

fn texture_bytes_with_texel_size(
    extent: [u32; 2],
    layers: u32,
    levels: u32,
    bytes_per_texel: u64,
) -> Result<u64, CanvasRenderError> {
    if extent.contains(&0) || layers == 0 || levels == 0 {
        return Err(CanvasRenderError::InvalidEnvironment {
            reason: "环境纹理布局不能为空",
        });
    }
    let allowed = u32::BITS - extent[0].max(extent[1]).leading_zeros();
    if levels > allowed {
        return Err(CanvasRenderError::InvalidEnvironment {
            reason: "环境纹理mip超出实际尺寸",
        });
    }
    (0..levels).try_fold(0_u64, |sum, level| {
        let width = u64::from((extent[0] >> level).max(1));
        let height = u64::from((extent[1] >> level).max(1));
        width
            .checked_mul(height)
            .and_then(|bytes| bytes.checked_mul(u64::from(layers)))
            .and_then(|bytes| bytes.checked_mul(bytes_per_texel))
            .and_then(|bytes| sum.checked_add(bytes))
            .ok_or_else(capacity_overflow)
    })
}

impl EnvironmentLayout {
    /// 单张真实RGBA32F投影grid；相同尺寸的两张Texture分别收费。
    pub(super) fn projection_bytes() -> Result<u64, CanvasRenderError> {
        texture_bytes_with_texel_size([PROJECTION_SIZE; 2], 6, 1, 16)
    }

    pub(super) fn new(
        capabilities: &EnvironmentCapabilities,
        extent: [u32; 2],
        payload_bytes: u64,
    ) -> Result<Self, CanvasRenderError> {
        capabilities.require_cook()?;
        let [width, height] = extent;
        if !(2..=4096).contains(&width) || height.checked_mul(2) != Some(width) {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "HDR环境要求2:1全景且宽度2到4096",
            });
        }
        let source_cube_size = width
            .div_ceil(4)
            .checked_next_power_of_two()
            .ok_or_else(capacity_overflow)?
            .max(256);
        if width.max(height).max(source_cube_size) > capabilities.limits.max_texture_dimension_2d {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "全景或派生Cube超过已请求设备D2限制",
            });
        }
        let source_mip_count = u32::BITS - source_cube_size.leading_zeros();
        let panorama_bytes = texture_bytes(extent, 1, 1)?;
        if payload_bytes != panorama_bytes {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "HDR环境RGBA16F载荷与实际全景尺寸不符",
            });
        }
        Ok(Self {
            source_extent: extent,
            source_cube_size,
            source_mip_count,
            panorama_bytes,
            source_cube_bytes: texture_bytes([source_cube_size; 2], 6, source_mip_count)?,
            projection_radiance_bytes: Self::projection_bytes()?,
            projection_directions_bytes: Self::projection_bytes()?,
            diffuse_bytes: texture_bytes([DIFFUSE_SIZE; 2], 6, 1)?,
            prefilter_bytes: texture_bytes([PREFILTER_SIZE; 2], 6, PREFILTER_MIPS)?,
            dfg_bytes: texture_bytes([DFG_SIZE; 2], 1, 1)?,
        })
    }
}
