//! 部分HDR源行的纯计划；不创建GPU对象、不复制整幅padding载荷。
use super::super::{budget::upload_staging, layout::capacity_overflow};
use crate::canvas_wgpu::CanvasRenderError;
use std::ops::Range;

/// full_extent始终是原全景；源span紧密排列，Copy字节则含每行完整256B stride。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene::environment) struct HdrRowsPlan {
    pub full_extent: [u32; 2],
    pub origin_y: u32,
    pub row_count: u32,
    pub source_range: Range<usize>,
    pub logical_bytes: u64,
    pub stride: u32,
    pub padded_bytes: u64,
    pub staging_bytes: u64,
}

/// 在整帧首次prepare前验证完整载荷、目标坐标、实际块尺寸与所有算术。
/// staging沿用整批前缀已收费、bytes=0 upfront prepare的保守碎片证明。
pub(in crate::canvas_wgpu::scene::environment) fn plan_source_rows(
    extent: [u32; 2],
    rows: Range<u32>,
    payload_len: u64,
    limits: &wgpu::Limits,
    max_chunk_bytes: u64,
) -> Result<HdrRowsPlan, CanvasRenderError> {
    let [width, height] = extent;
    if extent.contains(&0)
        || width.max(height) > limits.max_texture_dimension_2d
        || rows.start >= rows.end
        || rows.end > height
    {
        return Err(invalid("HDR源行范围或完整D2尺寸不满足实际设备限制"));
    }
    let row = u64::from(width)
        .checked_mul(8)
        .ok_or_else(capacity_overflow)?;
    let full_bytes = row
        .checked_mul(u64::from(height))
        .ok_or_else(capacity_overflow)?;
    if payload_len != full_bytes || usize::try_from(full_bytes).is_err() {
        return Err(invalid("HDR源行必须属于长度匹配且可寻址的完整RGBA16F载荷"));
    }
    let count = rows
        .end
        .checked_sub(rows.start)
        .ok_or_else(capacity_overflow)?;
    let start = row
        .checked_mul(u64::from(rows.start))
        .ok_or_else(capacity_overflow)?;
    let end = row
        .checked_mul(u64::from(rows.end))
        .ok_or_else(capacity_overflow)?;
    let logical_bytes = row
        .checked_mul(u64::from(count))
        .ok_or_else(capacity_overflow)?;
    let stride = row
        .checked_add(255)
        .and_then(|value| value.checked_div(256))
        .and_then(|value| value.checked_mul(256))
        .ok_or_else(capacity_overflow)?;
    let staging_bytes = upload_staging([width, count], max_chunk_bytes, limits)?;
    let stride = u32::try_from(stride).map_err(|_| invalid("HDR源行stride超过Copy的u32 ABI"))?;
    let padded_bytes = u64::from(stride)
        .checked_mul(u64::from(count))
        .ok_or_else(capacity_overflow)?;
    Ok(HdrRowsPlan {
        full_extent: extent,
        origin_y: rows.start,
        row_count: count,
        source_range: usize::try_from(start).map_err(|_| capacity_overflow())?
            ..usize::try_from(end).map_err(|_| capacity_overflow())?,
        logical_bytes,
        stride,
        padded_bytes,
        staging_bytes,
    })
}

fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidEnvironment { reason }
}
