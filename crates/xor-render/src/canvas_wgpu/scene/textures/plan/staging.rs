//! 常数时间块行暂存上界；只改变行计数，保留既有分块碎片公式。
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn plan(
    row_bytes: u64,
    rows: u32,
    limits: &wgpu::Limits,
    max_chunk: u64,
) -> Result<(u32, u64, u64, u64), CanvasRenderError> {
    let invalid = |reason| CanvasRenderError::InvalidSceneMaterial { reason };
    let overflow = || invalid("纹理上传字节算术溢出");
    let capacity =
        |resource, required_bytes, max_bytes| CanvasRenderError::SceneBufferCapacityExceeded {
            resource,
            required_bytes,
            max_bytes,
        };
    let align = u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let stride = row_bytes
        .checked_add(align - 1)
        .and_then(|n| (n / align).checked_mul(align))
        .ok_or_else(overflow)?;
    if max_chunk > limits.max_buffer_size {
        return Err(capacity("纹理暂存块", max_chunk, limits.max_buffer_size));
    }
    if !max_chunk.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT) {
        return Err(invalid("纹理暂存块容量未满足mapped buffer的4B对齐"));
    }
    if stride == 0 || stride > max_chunk {
        return Err(capacity("纹理上传行", stride, max_chunk));
    }
    let gpu_stride =
        u32::try_from(stride).map_err(|_| capacity("纹理行步长", stride, u64::from(u32::MAX)))?;
    let rows = u64::from(rows);
    let padded = stride.checked_mul(rows).ok_or_else(overflow)?;
    let last = stride
        .checked_mul(rows.checked_sub(1).ok_or_else(overflow)?)
        .and_then(|n| n.checked_add(row_bytes))
        .ok_or_else(overflow)?;
    let crossings = (rows - 1) / (max_chunk / stride);
    let fragments = (max_chunk % stride)
        .checked_mul(crossings)
        .ok_or_else(overflow)?;
    let staging = padded
        .checked_add(stride - 1)
        .and_then(|n| n.checked_add(255))
        .and_then(|n| n.checked_add(fragments))
        .ok_or_else(overflow)?;
    Ok((gpu_stride, padded, last, staging))
}
