//! HOST域只计受控载荷/保守元数据容量；不是RSS，也不复用GPU资源账本。
use crate::production::{EnvironmentAssetKey, RenderEnvironmentAsset};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::production) enum HostMemoryError {
    CapacityOverflow,
    BudgetExceeded {
        requested_bytes: u64,
        reserved_bytes: u64,
        max_bytes: u64,
    },
    OwnerLimit,
    RegistryBusy,
    RegistryClosed,
    AlreadyManaged,
    InvalidResize,
}

#[derive(Debug)]
pub(super) struct HostAccount {
    pub(super) limit: u64,
    pub(super) used: AtomicU64,
}

#[derive(Debug, Clone)]
pub(in crate::production) struct HostMemory(pub(super) Arc<HostAccount>);

impl HostMemory {
    pub(in crate::production) fn new(limit: u64) -> Self {
        Self(Arc::new(HostAccount {
            limit,
            used: AtomicU64::new(0),
        }))
    }
    pub(in crate::production) fn limit_bytes(&self) -> u64 {
        self.0.limit
    }
    pub(in crate::production) fn used_bytes(&self) -> u64 {
        self.0.used.load(Ordering::Acquire)
    }
    pub(in crate::production) fn reserve(
        &self,
        bytes: u64,
    ) -> Result<super::reservation::HostReservation, HostMemoryError> {
        self.charge(bytes)?;
        Ok(super::reservation::HostReservation::new(
            self.clone(),
            bytes,
        ))
    }
    pub(super) fn charge(&self, bytes: u64) -> Result<(), HostMemoryError> {
        // 同一CAS检查加法和额度，并发任务不能先check后各自超额fetch_add。
        self.0
            .used
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |used| {
                used.checked_add(bytes).filter(|next| *next <= self.0.limit)
            })
            .map(|_| ())
            .map_err(|used| {
                if used.checked_add(bytes).is_none() {
                    HostMemoryError::CapacityOverflow
                } else {
                    HostMemoryError::BudgetExceeded {
                        requested_bytes: bytes,
                        reserved_bytes: used,
                        max_bytes: self.0.limit,
                    }
                }
            })
    }
    pub(super) fn release(&self, bytes: u64) {
        let previous = self.0.used.fetch_sub(bytes, Ordering::AcqRel);
        debug_assert!(previous >= bytes, "HOST凭证不能重复退款");
    }
    pub(in crate::production) fn preparation_bytes(
        pixels: u64,
        file_bytes: u64,
        header_bytes: u64,
        identity_bytes: u64,
    ) -> Result<u64, HostMemoryError> {
        pixels
            .checked_mul(48)
            .and_then(|v| v.checked_add(file_bytes))
            .and_then(|v| header_bytes.checked_mul(2).and_then(|h| v.checked_add(h)))
            .and_then(|v| v.checked_add(identity_bytes))
            .ok_or(HostMemoryError::CapacityOverflow)
    }
    pub(in crate::production) fn resident_bytes(
        pixels: u64,
        header_bytes: u64,
        identity_bytes: u64,
    ) -> Result<u64, HostMemoryError> {
        pixels
            .checked_mul(24)
            .and_then(|v| v.checked_add(header_bytes))
            .and_then(|v| v.checked_add(identity_bytes))
            .ok_or(HostMemoryError::CapacityOverflow)
    }
    pub(in crate::production) fn identity_bytes(
        key: &EnvironmentAssetKey,
    ) -> Result<u64, HostMemoryError> {
        // H包络头/元数据内容；独立K包络两个业务String、实际PreparedPayload及五个Arc控制，不能借control64KiB抵扣。
        let fixed = std::mem::size_of::<EnvironmentAssetKey>()
            + RenderEnvironmentAsset::prepared_source_bytes()
            + std::mem::size_of::<HostAllocation>()
            + 10 * std::mem::size_of::<usize>()
            + super::retirement::owner_record_bytes();
        key.namespace
            .capacity()
            .checked_add(key.key.capacity())
            .and_then(|v| v.checked_add(fixed))
            .and_then(|v| u64::try_from(v).ok())
            .ok_or(HostMemoryError::CapacityOverflow)
    }
}

#[derive(Debug)]
struct HostAllocation {
    account: HostMemory,
    bytes: u64,
}
impl Drop for HostAllocation {
    fn drop(&mut self) {
        self.account.release(self.bytes);
    }
}

/// 只共享实际owner的容量凭证；同内容新物理派生仍必须另行reserve。
#[derive(Debug, Clone)]
pub(in crate::production) struct HostLease(Arc<HostAllocation>);
impl HostLease {
    pub(super) fn new(account: HostMemory, bytes: u64) -> Self {
        Self(Arc::new(HostAllocation { account, bytes }))
    }
    pub(in crate::production) fn bytes(&self) -> u64 {
        self.0.bytes
    }
    #[cfg(test)]
    pub(in crate::production) fn same_allocation(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub(in crate::production) fn is_sole_owner(&self) -> bool {
        // 不提供可升级Weak，registry独占时不会出现外部重新生出asset的竞争。
        Arc::strong_count(&self.0) == 1
    }
}
