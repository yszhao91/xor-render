//! 源Args与route有序边界先验，不允许内部伪造目录把相同bin重复计作一个run。
use crate::canvas_wgpu::{CanvasRenderError, scene::mesh::IndirectRun};

pub(super) fn validate(runs: &[IndirectRun], bins: u32) -> Result<(), CanvasRenderError> {
    let mut previous_end = 0;
    for run in runs {
        if run.bins.start >= run.bins.end || run.bins.end > bins || run.bins.start < previous_end {
            return Err(invalid(
                "压缩来源run必须非空、有序、互不重叠且位于物理bin目录内",
            ));
        }
        previous_end = run.bins.end;
    }
    Ok(())
}

pub(super) fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_draw_count_catalog".to_owned(),
        reason,
    }
}

pub(super) fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "GPU DrawCount目录容量算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}
