//! 分域错误保留真实额度和设备限制，不能冒用灯错误或恢复scope耗尽。
use super::super::occlusion::OcclusionProducerError;
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudgetError};

pub(in crate::canvas_wgpu::scene) fn map(error: OcclusionProducerError) -> CanvasRenderError {
    match error {
        OcclusionProducerError::InvalidInput(reason) => {
            CanvasRenderError::InvalidSceneOcclusion { reason }
        }
        OcclusionProducerError::CapacityOverflow => {
            CanvasRenderError::OcclusionResourceCapacityOverflow
        }
        OcclusionProducerError::DeviceCapacity {
            resource,
            bytes,
            limit,
        } => CanvasRenderError::SceneBufferCapacityExceeded {
            resource,
            required_bytes: bytes,
            max_bytes: limit,
        },
        OcclusionProducerError::Budget {
            requested_bytes,
            error:
                ResourceBudgetError::Capacity {
                    required_bytes,
                    limit_bytes,
                },
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "当前帧遮挡producer全部活版本逻辑容量",
            requested_bytes,
            reserved_bytes: required_bytes.saturating_sub(requested_bytes),
            max_bytes: limit_bytes,
        },
        OcclusionProducerError::Budget { .. } => {
            CanvasRenderError::OcclusionResourceCapacityOverflow
        }
    }
}

/// 只计算未来号；NoRender/关闭也不能消费失败Full计划的号。
pub(super) fn next_revision(current: u64, catalog_changed: bool) -> Result<u64, CanvasRenderError> {
    if catalog_changed {
        current
            .checked_add(1)
            .ok_or(CanvasRenderError::SceneOcclusionRevisionExhausted)
    } else {
        Ok(current)
    }
}
