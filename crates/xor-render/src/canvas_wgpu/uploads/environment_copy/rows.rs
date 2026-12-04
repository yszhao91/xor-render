//! whole image 与局部行范围的纯容量合同，必须在业务提交前验证。
use crate::canvas_wgpu::CanvasRenderError;
use std::ops::Range;

/// data 恰为指定行范围，origin_y 始终相对完整目标，不能将局部高度当 whole image。
#[derive(Clone, Copy, Debug)]
pub(in crate::canvas_wgpu) struct EnvironmentSourceRows<'a> {
    pub full_extent: [u32; 2],
    pub origin_y: u32,
    pub row_count: u32,
    pub data: &'a [u8],
}

impl EnvironmentSourceRows<'_> {
    /// 纯计划调用；检查全部算术及每行是否能放入实际暂存块。
    pub(in crate::canvas_wgpu) fn validate(
        &self,
        max_chunk_bytes: u64,
    ) -> Result<(), CanvasRenderError> {
        let range = self.validate_layout(max_chunk_bytes)?;
        if range.end - range.start != self.data.len() as u64 {
            return Err(invalid());
        }
        Ok(())
    }

    pub(super) fn validate_layout(
        &self,
        max_chunk_bytes: u64,
    ) -> Result<Range<u64>, CanvasRenderError> {
        let range = self.source_byte_range()?;
        let stride = self.padded_stride()?;
        if stride > max_chunk_bytes || stride > u64::from(u32::MAX) {
            return Err(invalid());
        }
        self.padded_bytes()?;
        Ok(range)
    }

    /// 原完整紧密图像内的真实 byte range；不包含每行暂存 padding。
    pub(in crate::canvas_wgpu) fn source_byte_range(
        &self,
    ) -> Result<Range<u64>, CanvasRenderError> {
        let [width, height] = self.full_extent;
        let end = self
            .origin_y
            .checked_add(self.row_count)
            .ok_or_else(invalid)?;
        if width == 0 || height == 0 || self.row_count == 0 || end > height {
            return Err(invalid());
        }
        let row_bytes = u64::from(width).checked_mul(8).ok_or_else(invalid)?;
        // 完整目标也必须可描述，不能仅局部范围小就绕过 whole image 溢出。
        row_bytes
            .checked_mul(u64::from(height))
            .ok_or_else(invalid)?;
        let start = row_bytes
            .checked_mul(u64::from(self.origin_y))
            .ok_or_else(invalid)?;
        let end = row_bytes.checked_mul(u64::from(end)).ok_or_else(invalid)?;
        Ok(start..end)
    }

    pub(in crate::canvas_wgpu) fn padded_bytes(&self) -> Result<u64, CanvasRenderError> {
        self.padded_stride()?
            .checked_mul(u64::from(self.row_count))
            .ok_or_else(invalid)
    }

    fn padded_stride(&self) -> Result<u64, CanvasRenderError> {
        u64::from(self.full_extent[0])
            .checked_mul(8)
            .and_then(|bytes| bytes.checked_add(255))
            .map(|bytes| bytes / 256 * 256)
            .ok_or_else(invalid)
    }
}

fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidEnvironment {
        reason: "环境源行范围、字节数或暂存行容量无效",
    }
}
