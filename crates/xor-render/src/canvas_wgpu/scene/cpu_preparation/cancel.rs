//! 合作取消只来自本次任务借用，不持线程局部/全局状态。
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::atomic::{AtomicBool, Ordering};
pub(in crate::canvas_wgpu::scene) fn checkpoint(
    cancel: Option<&AtomicBool>,
) -> Result<(), CanvasRenderError> {
    if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
        Err(CanvasRenderError::SceneCpuPreparationCancelled)
    } else {
        Ok(())
    }
}
