//! 固定HOST控制预留随全部外部handle存活；旧token不能无界占用字符串或owner记录。
use super::{
    config::{
        CONTROL_BASELINE_BYTES, ENVIRONMENT_PREPARATION_CONTROL_BYTES,
        ENVIRONMENT_PREPARATION_MAX_OWNERS,
    },
    error::EnvironmentPreparationError,
    memory::HostLease,
};
use std::sync::{
    atomic::{AtomicU32, AtomicU64, Ordering},
    Arc,
};

pub(super) struct ControlAccount {
    bytes: AtomicU64,
    owners: AtomicU32,
    // 仅负责持有具体HOST预留的Drop；不引入另一套收费账本或执行器。
    _host_charge: HostLease,
}

impl ControlAccount {
    pub(super) fn new(host_charge: HostLease) -> Arc<Self> {
        Arc::new(Self {
            bytes: AtomicU64::new(CONTROL_BASELINE_BYTES),
            owners: AtomicU32::new(0),
            _host_charge: host_charge,
        })
    }
    pub(super) fn reserve(
        self: &Arc<Self>,
        bytes: u64,
    ) -> Result<ControlLease, EnvironmentPreparationError> {
        self.owners
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < ENVIRONMENT_PREPARATION_MAX_OWNERS).then_some(n + 1)
            })
            .map_err(|_| EnvironmentPreparationError::OwnerLimit)?;
        let mut current = self.bytes.load(Ordering::Acquire);
        loop {
            let required = match current.checked_add(bytes) {
                Some(n) if n <= ENVIRONMENT_PREPARATION_CONTROL_BYTES => n,
                value => {
                    self.owners.fetch_sub(1, Ordering::AcqRel);
                    return Err(EnvironmentPreparationError::ControlLimit {
                        required_bytes: value.unwrap_or(u64::MAX),
                        limit_bytes: ENVIRONMENT_PREPARATION_CONTROL_BYTES,
                    });
                }
            };
            match self.bytes.compare_exchange_weak(
                current,
                required,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    return Ok(ControlLease {
                        account: self.clone(),
                        bytes,
                    });
                }
                Err(actual) => current = actual,
            }
        }
    }
    pub(super) fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Acquire)
    }
    pub(super) fn owners(&self) -> u32 {
        self.owners.load(Ordering::Acquire)
    }
}

pub(super) struct ControlLease {
    account: Arc<ControlAccount>,
    bytes: u64,
}
impl Drop for ControlLease {
    fn drop(&mut self) {
        self.account.bytes.fetch_sub(self.bytes, Ordering::AcqRel);
        self.account.owners.fetch_sub(1, Ordering::AcqRel);
    }
}
