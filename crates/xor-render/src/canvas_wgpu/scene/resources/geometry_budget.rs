//! 几何所有实际页共用同一全活账本，拒绝发生在任何GPU创建和业务mutation之前。
#[cfg(test)]
mod tests;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceReservation},
};

pub(super) fn reserve(
    budget: &ResourceBudget,
    bytes: u64,
) -> Result<ResourceReservation, CanvasRenderError> {
    budget.reserve(bytes).map_err(|error| match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "场景共享几何Buffer",
            requested_bytes: bytes,
            reserved_bytes: required_bytes - bytes,
            max_bytes: limit_bytes,
        },
        ResourceBudgetError::ArithmeticOverflow => overflow(),
        ResourceBudgetError::ReservationExceeded { .. } => unreachable!("整批准入"),
    })
}

pub(super) fn sum(parts: impl IntoIterator<Item = u64>) -> Result<u64, CanvasRenderError> {
    parts.into_iter().try_fold(0_u64, |sum, bytes| {
        sum.checked_add(bytes).ok_or_else(overflow)
    })
}

pub(super) fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "场景共享几何Buffer预算算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}

impl super::super::SceneRenderer {
    /// 总量由实际分页owner构造时合计，保留既有窄诊断出口。
    pub(in crate::canvas_wgpu::scene) fn geometry_memory(
        &self,
    ) -> crate::production::GeometryBufferMemory {
        self.geometry_pages.memory()
    }
}
