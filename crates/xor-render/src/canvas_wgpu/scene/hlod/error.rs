//! 原纯计划错误域；非法结构/额度失败不得提交半代对象或Cut资源。
use crate::canvas_scene::CanvasHlodError;
use crate::canvas_wgpu::CanvasRenderError;
pub(in crate::canvas_wgpu::scene) fn map(error: CanvasHlodError) -> CanvasRenderError {
    match error {
        CanvasHlodError::CapacityExceeded {
            required, limit, ..
        } => CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "HLOD冷来源工作",
            required_bytes: required,
            max_bytes: limit,
        },
        CanvasHlodError::InvalidGroup { group_id, reason } => {
            CanvasRenderError::InvalidSceneInstance {
                object_id: group_id,
                reason,
            }
        }
        CanvasHlodError::InvalidSource { object_id, reason } => {
            CanvasRenderError::InvalidSceneInstance { object_id, reason }
        }
        CanvasHlodError::AllocationFailed(_) => CanvasRenderError::InvalidSceneInstance {
            object_id: "__xor_hlod".into(),
            reason: "HLOD冷来源目录分配失败",
        },
    }
}
