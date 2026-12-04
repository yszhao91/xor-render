//! 一个heavy对应一个完成槽；宿主只try_lock，worker不持锁执行I/O或派生。
use super::{
    error::{EnvironmentPreparationDeferReason, EnvironmentPreparationError},
    handle::RequestState,
    timings::EnvironmentPreparationTimings,
};
use crate::production::RenderEnvironmentAsset;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, TryLockError,
};
use web_time::Instant;

pub(super) enum WorkerOutcome {
    Prepared(RenderEnvironmentAsset),
    Deferred {
        reason: EnvironmentPreparationDeferReason,
        required: u64,
    },
    Failed(EnvironmentPreparationError),
    Cancelled,
}
pub(super) struct WorkerMessage {
    pub request: Arc<RequestState>,
    pub outcome: WorkerOutcome,
    pub timings: EnvironmentPreparationTimings,
    pub ready_at: Instant,
}

pub(super) struct Mailbox {
    slot: Mutex<Option<WorkerMessage>>,
    pending: AtomicBool,
}
impl Mailbox {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            slot: Mutex::new(None),
            pending: AtomicBool::new(false),
        })
    }
    pub(super) fn has_result(&self) -> bool {
        self.pending.load(Ordering::Acquire)
    }
    pub(super) fn try_take(&self) -> Result<Option<WorkerMessage>, ()> {
        let mut slot = match self.slot.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(()),
        };
        let result = slot.take();
        self.pending.store(false, Ordering::Release);
        Ok(result)
    }
    pub(super) fn publish(&self, message: WorkerMessage) {
        let mut slot = self.slot.lock().unwrap_or_else(|error| error.into_inner());
        assert!(slot.is_none(), "单heavy只能发布一个HDR CPU结果");
        *slot = Some(message);
        self.pending.store(true, Ordering::Release);
    }
}
