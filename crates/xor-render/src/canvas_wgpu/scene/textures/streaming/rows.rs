//! 全尾预付、实际块行逐片上传；RGBA/BC7/统计half分别用真实stride。
use super::*;
use crate::canvas_wgpu::{CanvasRenderError, uploads::TextureBlockLayout};
pub(super) struct RowChunk {
    pub key: String,
    pub cursor: Cursor,
    pub next: Cursor,
    pub extent: [u32; 2],
    pub origin_y: u32,
    pub source_range: std::ops::Range<usize>,
    pub padded_bytes: u64,
    pub staging_bytes: u64,
}
pub(super) fn plan(
    key: &str,
    source: &Source,
    tail: &Tail,
    cursor: Cursor,
    remaining: u64,
    staging_available: u64,
    max_chunk: u64,
) -> Result<Option<RowChunk>, CanvasRenderError> {
    let plane_count = 1 + 2 * usize::from(source.moments.is_some());
    if cursor.plane == plane_count {
        return Ok(None);
    }
    let format = if cursor.plane == 0 {
        tail.revision.format
    } else {
        wgpu::TextureFormat::Rgba16Float
    };
    let blocks = TextureBlockLayout::for_format(format).expect("候选实际格式已冷校验");
    let mip = &source.asset.mips[tail.revision.first_source_mip as usize + cursor.mip];
    let extent = [mip.width, mip.height];
    let row_bytes = blocks
        .row_bytes(extent)
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    let stride = row_bytes.div_ceil(256) * 256;
    let total_rows = blocks.rows(extent);
    // 原块行写入每块会留下不足一行的尾和256B起点对齐空隙；先按共同空间扣足。
    let overhead = stride
        .checked_add(254)
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    let rows = (remaining / stride)
        .min(max_chunk / stride)
        .min(staging_available.saturating_sub(overhead) / stride)
        .min(u64::from(total_rows - cursor.row)) as u32;
    if rows == 0 {
        return Ok(None);
    }
    let padded_bytes = stride * u64::from(rows);
    let staging_bytes = padded_bytes
        .checked_add(overhead)
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    let start = u64::from(cursor.row) * row_bytes;
    let end = start + u64::from(rows) * row_bytes;
    let source_range = usize::try_from(start)
        .ok()
        .zip(usize::try_from(end).ok())
        .map(|(a, b)| a..b)
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    let block_height = if matches!(
        format,
        wgpu::TextureFormat::Bc7RgbaUnorm | wgpu::TextureFormat::Bc7RgbaUnormSrgb
    ) {
        4
    } else {
        1
    };
    let origin_y = cursor.row * block_height;
    let height = (rows * block_height).min(extent[1] - origin_y);
    let mut next = Cursor {
        row: cursor.row + rows,
        ..cursor
    };
    if next.row == total_rows {
        next.row = 0;
        next.mip += 1;
    }
    if next.mip == tail.revision.mip_count {
        next.mip = 0;
        next.plane += 1;
    }
    Ok(Some(RowChunk {
        key: key.into(),
        cursor,
        next,
        extent: [extent[0], height],
        origin_y,
        source_range,
        padded_bytes,
        staging_bytes,
    }))
}
pub(super) fn data<'a>(source: &'a Source, tail: &Tail, cursor: Cursor) -> &'a [u8] {
    let level = tail.revision.first_source_mip as usize + cursor.mip;
    if cursor.plane == 0 {
        if tail.revision.derived_payload_digest.is_some() {
            &source
                .asset
                .cooked_bc7
                .as_ref()
                .expect("实际BC链已配对")
                .mips[level]
                .blocks
        } else {
            &source.asset.mips[level].rgba8
        }
    } else {
        let mip = &source
            .moments
            .as_ref()
            .expect("实际两plane与作者一同准入")
            .mips[level];
        if cursor.plane == 1 {
            &mip.mean_qxx
        } else {
            &mip.qyy_cross
        }
    }
}
