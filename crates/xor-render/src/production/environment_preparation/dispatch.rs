//! 主帧只做纯额度和小job准入；未提交Box只持初始头预留与空登记槽。
use super::{
    config::ENVIRONMENT_PREPARATION_CONTROL_BYTES,
    error::{EnvironmentPreparationDeferReason as Reason, EnvironmentPreparationError as Error},
    handle::EnvironmentPreparationHandle,
    memory::HostMemoryError,
    poll::EnvironmentPreparationPoll as Poll,
    service::{Blocked, EnvironmentPreparationService, Heavy},
    status::EnvironmentPreparationStage as Stage,
    worker::WorkerJob,
};
use std::sync::Arc;
use web_time::Instant;
use xor_job::TrySubmitErrorKind;

impl EnvironmentPreparationService {
    pub(super) fn dispatch_retirement(&mut self) {
        if self.retirement.is_some() {
            return;
        }
        self.retirement_probe_pending = false;
        let Some(jobs) = self.jobs.upgrade() else {
            return;
        };
        let Some(task) = self.registry.try_retire_one() else {
            return;
        };
        // 任务Drop只恢复Ready，真正guard仍在registry。队列Busy绝不会在主帧释放像素。
        match jobs.try_submit_detached_boxed(Box::new(task)) {
            Ok(handle) => self.retirement = Some(handle),
            Err(error) => {
                drop(error.into_job());
                self.retirement_probe_pending = true;
            }
        }
    }

    pub(super) fn dispatch_heavy(&mut self) -> Poll {
        let Some(request) = self.queued.clone() else {
            return Poll::Idle;
        };
        let handle = EnvironmentPreparationHandle(request.clone());
        if request.cancelled() || self.closed {
            self.queued = None;
            request.stage.set(Stage::Cancelled);
            return Poll::Cancelled { handle };
        }
        if self.blocked.as_ref().is_some_and(|blocked| {
            blocked.generation == request.generation && blocked.used == self.memory.used_bytes()
        }) {
            return Poll::Busy;
        }
        self.blocked = None;
        let Some(jobs) = self.jobs.upgrade().filter(|jobs| !jobs.is_stopping()) else {
            return self.reject_queued(handle, Error::JobSystemUnavailable);
        };
        let allowance = match request.data.context.header_allowance_bytes() {
            Ok(bytes) => bytes,
            Err(error) => return self.reject_queued(handle, Error::Import(error)),
        };
        if allowance
            .checked_add(ENVIRONMENT_PREPARATION_CONTROL_BYTES)
            .is_none_or(|bytes| bytes > self.memory.limit_bytes())
        {
            return self.reject_queued(
                handle,
                Error::HostLimit {
                    required_bytes: allowance.saturating_add(ENVIRONMENT_PREPARATION_CONTROL_BYTES),
                    limit_bytes: self.memory.limit_bytes(),
                },
            );
        }
        let owner = match self.registry.try_reserve_owner() {
            Ok(Some(owner)) => owner,
            Ok(None) => return self.defer_once(handle, Reason::RegistryBusy),
            Err(HostMemoryError::OwnerLimit) => {
                self.blocked = Some(Blocked {
                    generation: request.generation,
                    used: self.memory.used_bytes(),
                    required: allowance,
                });
                return self.defer_once(handle, Reason::OwnerLimit);
            }
            Err(error) => return self.reject_queued(handle, super::memory_error::map(error)),
        };
        let reservation = match self.memory.reserve(allowance) {
            Ok(reservation) => reservation,
            Err(HostMemoryError::BudgetExceeded { .. }) => {
                drop(owner);
                self.blocked = Some(Blocked {
                    generation: request.generation,
                    used: self.memory.used_bytes(),
                    required: allowance,
                });
                return self.defer_once(handle, Reason::CpuResident);
            }
            Err(error) => return self.reject_queued(handle, super::memory_error::map(error)),
        };
        request.stage.set(Stage::Queued);
        let job = WorkerJob {
            request: request.clone(),
            mailbox: self.mailbox.clone(),
            memory: self.memory.clone(),
            owner: Some(owner),
            reservation: Some(reservation),
            enqueued: Instant::now(),
        };
        match jobs.try_submit_detached_boxed(Box::new(job)) {
            Ok(job) => {
                self.queued = None;
                self.reported_defer = None;
                self.heavy = Some(Heavy {
                    handle: job,
                    request,
                });
                self.counters.submitted = self.counters.submitted.saturating_add(1);
                Poll::Busy
            }
            Err(error) => {
                let kind = error.kind();
                drop(error.into_job());
                match kind {
                    TrySubmitErrorKind::Busy | TrySubmitErrorKind::Capacity => {
                        self.defer_once(handle, Reason::JobQueueBusy)
                    }
                    TrySubmitErrorKind::Stopping => {
                        self.reject_queued(handle, Error::JobSystemUnavailable)
                    }
                    TrySubmitErrorKind::IdExhausted => {
                        self.reject_queued(handle, Error::GenerationExhausted)
                    }
                }
            }
        }
    }

    fn reject_queued(&mut self, handle: EnvironmentPreparationHandle, error: Error) -> Poll {
        debug_assert!(self
            .queued
            .as_ref()
            .is_some_and(|value| Arc::ptr_eq(value, &handle.0)));
        self.queued = None;
        handle.0.stage.set(Stage::Failed);
        Poll::Failed { handle, error }
    }
}
