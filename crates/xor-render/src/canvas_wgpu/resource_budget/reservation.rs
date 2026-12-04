//! CPU计划拥有整批预留；未提交计划或暂存拒绝时自动退回未使用容量。
use super::{
    account::{Account, ResourceBudgetError},
    lease::ResourceLease,
};
use std::sync::Arc;

#[derive(Debug)]
pub(in crate::canvas_wgpu) struct ResourceReservation {
    account: Arc<Account>,
    remaining: u64,
}

impl ResourceReservation {
    pub(super) fn new(account: Arc<Account>, remaining: u64) -> Self {
        Self { account, remaining }
    }

    /// 从已准入总量中移交凭证；移交不重新收费，拒绝保持原预留不变。
    pub(in crate::canvas_wgpu) fn lease(
        &mut self,
        bytes: u64,
    ) -> Result<ResourceLease, ResourceBudgetError> {
        if bytes > self.remaining {
            return Err(ResourceBudgetError::ReservationExceeded {
                requested_bytes: bytes,
                remaining_bytes: self.remaining,
            });
        }
        let id = self.account.next_id()?;
        self.remaining -= bytes;
        Ok(ResourceLease::new(self.account.clone(), id, bytes))
    }

    pub(in crate::canvas_wgpu) fn remaining_bytes(&self) -> u64 {
        self.remaining
    }
}

impl Drop for ResourceReservation {
    fn drop(&mut self) {
        self.account.release(self.remaining);
    }
}
