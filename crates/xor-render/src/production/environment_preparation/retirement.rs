//! 有界registry保最后真实asset；退休Job仅复制小owner，Busy/丢弃任务不释放大像素。
use super::{
    memory::{HostMemory, HostMemoryError},
    reservation::HostReservation,
};
use crate::production::RenderEnvironmentAsset;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
    Arc, Mutex,
};
use xor_job::Job;

const RESERVED: u8 = 0;
const READY: u8 = 1;
const RETIRING: u8 = 2;
const RELEASED: u8 = 3;

struct OwnerRecord {
    asset: Mutex<Option<RenderEnvironmentAsset>>,
    state: AtomicU8,
    capacity: AtomicU64,
}
pub(super) fn owner_record_bytes() -> usize {
    // 每个真实guard的inline Asset/Mutex/Arc及registry槽也由K保守包络。
    std::mem::size_of::<OwnerRecord>() + 3 * std::mem::size_of::<usize>()
}
struct RegistryCore {
    records: Mutex<Vec<Arc<OwnerRecord>>>,
    max_owners: usize,
    closed: AtomicBool,
    retirement_busy: AtomicBool,
}

/// 宿主关闭时仍需pump到空，再Drop服务/最后池引用；关闭不是把活guard扔在主帧。
pub(in crate::production) struct OwnerRegistry(Arc<RegistryCore>);
pub(in crate::production) struct OwnerRegistryStats {
    pub(in crate::production) owner_count: usize,
    pub(in crate::production) ready_to_retire_bytes: u64,
    pub(in crate::production) retiring_bytes: u64,
}
impl OwnerRegistry {
    pub(in crate::production) fn new(max_owners: usize) -> Self {
        Self(Arc::new(RegistryCore {
            records: Mutex::new(Vec::with_capacity(max_owners)),
            max_owners,
            closed: AtomicBool::new(false),
            retirement_busy: AtomicBool::new(false),
        }))
    }
    pub(in crate::production) fn try_reserve_owner(
        &self,
    ) -> Result<Option<OwnerSlot>, HostMemoryError> {
        let Ok(mut records) = self.0.records.try_lock() else {
            return Ok(None);
        };
        if self.0.closed.load(Ordering::Acquire) {
            return Err(HostMemoryError::RegistryClosed);
        }
        records.retain(|record| record.state.load(Ordering::Acquire) != RELEASED);
        if records.len() >= self.0.max_owners {
            return Err(HostMemoryError::OwnerLimit);
        }
        let record = Arc::new(OwnerRecord {
            asset: Mutex::new(None),
            state: AtomicU8::new(RESERVED),
            capacity: AtomicU64::new(0),
        });
        records.push(record.clone());
        Ok(Some(OwnerSlot {
            record,
            published: false,
        }))
    }
    pub(in crate::production) fn close(&self) {
        self.0.closed.store(true, Ordering::Release);
    }
    pub(in crate::production) fn is_empty(&self) -> bool {
        self.owner_count() == Some(0)
    }
    pub(in crate::production) fn owner_count(&self) -> Option<usize> {
        let Ok(records) = self.0.records.try_lock() else {
            return None;
        };
        Some(
            records
                .iter()
                .filter(|r| r.state.load(Ordering::Acquire) != RELEASED)
                .count(),
        )
    }
    pub(in crate::production) fn try_stats(&self) -> Option<OwnerRegistryStats> {
        let Ok(records) = self.0.records.try_lock() else {
            return None;
        };
        let mut stats = OwnerRegistryStats {
            owner_count: 0,
            ready_to_retire_bytes: 0,
            retiring_bytes: 0,
        };
        for record in records.iter() {
            let state = record.state.load(Ordering::Acquire);
            if state == RELEASED {
                continue;
            }
            stats.owner_count += 1;
            let capacity = record.capacity.load(Ordering::Acquire);
            if state == RETIRING {
                stats.retiring_bytes = stats.retiring_bytes.checked_add(capacity)?;
            } else if state == READY {
                let Ok(asset) = record.asset.try_lock() else {
                    return None;
                };
                if asset
                    .as_ref()
                    .is_some_and(RenderEnvironmentAsset::host_is_sole_owner)
                {
                    stats.ready_to_retire_bytes =
                        stats.ready_to_retire_bytes.checked_add(capacity)?;
                }
            }
        }
        Some(stats)
    }
    pub(in crate::production) fn try_retire_one(&self) -> Option<RetirementTask> {
        let Ok(mut records) = self.0.records.try_lock() else {
            return None;
        };
        records.retain(|record| record.state.load(Ordering::Acquire) != RELEASED);
        for record in records.iter() {
            if record.state.load(Ordering::Acquire) != READY {
                continue;
            }
            let Ok(asset) = record.asset.try_lock() else {
                continue;
            };
            let Some(asset) = asset.as_ref() else {
                continue;
            };
            if !asset.host_is_sole_owner() {
                continue;
            }
            if self
                .0
                .retirement_busy
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
            {
                return None;
            }
            if record
                .state
                .compare_exchange(READY, RETIRING, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                return Some(RetirementTask {
                    record: record.clone(),
                    core: self.0.clone(),
                });
            }
            self.0.retirement_busy.store(false, Ordering::Release);
        }
        None
    }
}

/// 重worker在任何probe/像素分配前先占槽；失败Drop槽不会发布部分asset。
pub(in crate::production) struct OwnerSlot {
    record: Arc<OwnerRecord>,
    published: bool,
}
impl OwnerSlot {
    pub(in crate::production) fn finish(
        mut self,
        mut asset: RenderEnvironmentAsset,
        mut reservation: HostReservation,
        resident_bytes: u64,
    ) -> Result<RenderEnvironmentAsset, HostMemoryError> {
        if asset.host_is_managed() {
            return Err(HostMemoryError::AlreadyManaged);
        }
        let pixels = u64::from(asset.width())
            .checked_mul(u64::from(asset.height()))
            .ok_or(HostMemoryError::CapacityOverflow)?;
        let minimum =
            HostMemory::resident_bytes(pixels, 0, HostMemory::identity_bytes(asset.asset_key())?)?;
        if resident_bytes < minimum {
            return Err(HostMemoryError::InvalidResize);
        }
        // 调用方已在此之前真实Drop压缩文件/decoder/probe/half工作Vec。
        reservation.shrink_to(resident_bytes)?;
        asset.attach_host_lease(reservation.into_lease())?;
        self.record.capacity.store(
            asset.host_capacity_bytes().expect("刚附加的HOST票据"),
            Ordering::Release,
        );
        let Ok(mut guard) = self.record.asset.try_lock() else {
            return Err(HostMemoryError::RegistryBusy);
        };
        *guard = Some(asset.clone());
        drop(guard);
        self.published = true;
        self.record.state.store(READY, Ordering::Release);
        Ok(asset)
    }
}
impl Drop for OwnerSlot {
    fn drop(&mut self) {
        if !self.published {
            self.record.state.store(RELEASED, Ordering::Release);
        }
    }
}

/// 只有execute的真实worker释放像素；未获准boxed任务Drop仅恢复可退休状态。
pub(in crate::production) struct RetirementTask {
    record: Arc<OwnerRecord>,
    core: Arc<RegistryCore>,
}
impl Job for RetirementTask {
    fn execute(&mut self) {
        if self.record.state.load(Ordering::Acquire) != RETIRING {
            return;
        }
        let Ok(mut guard) = self.record.asset.try_lock() else {
            return;
        };
        let asset = guard.take();
        drop(guard);
        drop(asset);
        self.record.state.store(RELEASED, Ordering::Release);
    }
    fn name(&self) -> &str {
        "HDR受管源退休"
    }
}
impl Drop for RetirementTask {
    fn drop(&mut self) {
        let _ = self.record.state.compare_exchange(
            RETIRING,
            READY,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
        self.core.retirement_busy.store(false, Ordering::Release);
    }
}
