//! 计划先锁定可复用owner并消费新租约，图预检可看到真实身份而GPU尚未创建。
use super::{
    requests::requests, AttachmentAllocation, AttachmentPool, AttachmentRequest, AttachmentRole,
    FrameTargetLayout,
};
#[cfg(test)]
use crate::canvas_wgpu::resource_budget::ResourceReservation;
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
    CanvasRenderError,
};
use std::sync::Arc;

#[derive(Debug)]
enum PlannedSource {
    Reuse(Arc<AttachmentAllocation>),
    New(ResourceLease),
}
#[derive(Debug)]
pub(in crate::canvas_wgpu) struct PlannedAttachment {
    request: AttachmentRequest,
    source: PlannedSource,
}
impl PlannedAttachment {
    pub(in crate::canvas_wgpu) fn key(&self) -> super::AttachmentKey {
        self.request.key
    }
    pub(in crate::canvas_wgpu) fn lease(&self) -> &ResourceLease {
        match &self.source {
            PlannedSource::Reuse(owner) => owner.lease(),
            PlannedSource::New(lease) => lease,
        }
    }
}
#[derive(Debug)]
pub(in crate::canvas_wgpu) struct AdmittedTargetAllocations {
    entries: Vec<PlannedAttachment>,
}
impl AdmittedTargetAllocations {
    /// 预算不足只做已闲置记录GC，然后重试一次；拒绝不驱逐active版本。
    pub(in crate::canvas_wgpu) fn plan(
        pool: &mut AttachmentPool,
        budget: &ResourceBudget,
        layout: FrameTargetLayout,
    ) -> Result<Self, CanvasRenderError> {
        Self::plan_requests(pool, budget, requests(layout))
    }
    /// 作者任务仍走同池/同计费；有界请求不能伪造不可写零值资源。
    pub(in crate::canvas_wgpu) fn plan_requests(
        pool: &mut AttachmentPool,
        budget: &ResourceBudget,
        requests: Vec<AttachmentRequest>,
    ) -> Result<Self, CanvasRenderError> {
        if requests.len() > 64
            || requests
                .iter()
                .enumerate()
                .any(|(i, r)| requests[..i].iter().any(|p| p.role == r.role))
        {
            return Err(CanvasRenderError::FrameTargetCapacityOverflow);
        }
        let selections: Vec<_> = requests
            .iter()
            .map(|r| pool.select(r.key, r.immutable_zero))
            .collect();
        let bytes = requests
            .iter()
            .zip(&selections)
            .filter(|(_, owner)| owner.is_none())
            .try_fold(0u64, |a, (r, _)| a.checked_add(r.key.logical_bytes().ok()?))
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        let mut reservation = match budget.reserve(bytes) {
            Err(ResourceBudgetError::Capacity { .. }) => {
                pool.evict_idle();
                budget.reserve(bytes)
            }
            result => result,
        }
        .map_err(|error| budget_error(error, bytes))?;
        let entries = requests
            .into_iter()
            .zip(selections)
            .map(|(request, selected)| {
                let source = match selected {
                    Some(owner) => PlannedSource::Reuse(owner),
                    None => PlannedSource::New(
                        reservation
                            .lease(request.key.logical_bytes()?)
                            .map_err(|error| budget_error(error, bytes))?,
                    ),
                };
                Ok(PlannedAttachment { request, source })
            })
            .collect::<Result<Vec<_>, CanvasRenderError>>()?;
        debug_assert_eq!(reservation.remaining_bytes(), 0);
        Ok(Self { entries })
    }
    /// probe采用相同创建器，但独立账本和空缓存不能作为池寿命证据。
    #[cfg(test)]
    pub(super) fn from_reservation(
        layout: FrameTargetLayout,
        mut reservation: ResourceReservation,
    ) -> Self {
        assert_eq!(reservation.remaining_bytes(), layout.logical_bytes());
        let entries = requests(layout)
            .into_iter()
            .map(|request| {
                let lease = reservation
                    .lease(request.key.logical_bytes().expect("probe描述合法"))
                    .expect("probe已整体准入");
                PlannedAttachment {
                    request,
                    source: PlannedSource::New(lease),
                }
            })
            .collect();
        assert_eq!(reservation.remaining_bytes(), 0);
        Self { entries }
    }
    pub(in crate::canvas_wgpu) fn get(&self, role: AttachmentRole) -> Option<&PlannedAttachment> {
        self.entries.iter().find(|entry| entry.request.role == role)
    }
    pub(in crate::canvas_wgpu) fn create(
        self,
        device: &wgpu::Device,
        pool: &mut AttachmentPool,
    ) -> Vec<(AttachmentRole, Arc<AttachmentAllocation>)> {
        self.create_pending(device).commit(pool)
    }
    pub(in crate::canvas_wgpu) fn create_pending(
        self,
        device: &wgpu::Device,
    ) -> PendingTargetAllocations {
        let entries = self
            .entries
            .into_iter()
            .map(|entry| {
                let (owner, created) = match entry.source {
                    PlannedSource::Reuse(owner) => (owner, false),
                    PlannedSource::New(lease) => (
                        AttachmentAllocation::create(
                            device,
                            entry.request.key,
                            entry.request.label,
                            entry.request.immutable_zero,
                            lease,
                        ),
                        true,
                    ),
                };
                (entry.request.role, owner, created)
            })
            .collect();
        PendingTargetAllocations { entries }
    }
}
fn budget_error(error: ResourceBudgetError, bytes: u64) -> CanvasRenderError {
    match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "生产帧附件",
            requested_bytes: bytes,
            reserved_bytes: required_bytes - bytes,
            max_bytes: limit_bytes,
        },
        ResourceBudgetError::ArithmeticOverflow => CanvasRenderError::FrameTargetCapacityOverflow,
        ResourceBudgetError::ReservationExceeded { .. } => unreachable!("整批准入后仅消费计划费用"),
    }
}

/// 未发布附件事务；失败丢弃可释放新租约，不保入池的半成品。
pub(in crate::canvas_wgpu) struct PendingTargetAllocations {
    entries: Vec<(AttachmentRole, Arc<AttachmentAllocation>, bool)>,
}
impl PendingTargetAllocations {
    pub(in crate::canvas_wgpu) fn get(
        &self,
        role: AttachmentRole,
    ) -> Option<&Arc<AttachmentAllocation>> {
        self.entries
            .iter()
            .find(|(r, _, _)| *r == role)
            .map(|(_, o, _)| o)
    }
    pub(in crate::canvas_wgpu) fn commit(
        self,
        pool: &mut AttachmentPool,
    ) -> Vec<(AttachmentRole, Arc<AttachmentAllocation>)> {
        self.entries
            .into_iter()
            .map(|(role, owner, created)| {
                pool.record_allocation(created);
                pool.insert(&owner);
                (role, owner)
            })
            .collect()
    }
}
