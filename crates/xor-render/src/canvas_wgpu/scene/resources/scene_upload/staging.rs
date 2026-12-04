//! 共享场景暂存合计，仅处理已经按实际Copy写入留好对齐余量的数字。
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn checked_staging_sum(
    parts: impl IntoIterator<Item = u64>,
) -> Result<u64, CanvasRenderError> {
    parts.into_iter().try_fold(0_u64, |sum, bytes| {
        sum.checked_add(bytes)
            .ok_or(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "场景上传暂存算术",
                required_bytes: u64::MAX,
                max_bytes: u64::MAX - 1,
            })
    })
}
