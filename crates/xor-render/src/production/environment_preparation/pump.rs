//! 每轮至多消费一个结果、提交一个重job与一个退休job，不等待工作线程或锁。
use super::{
    error::{EnvironmentPreparationDeferReason, EnvironmentPreparationError},
    handle::EnvironmentPreparationHandle,
    mailbox::{WorkerMessage, WorkerOutcome},
    poll::{EnvironmentPreparationPoll as Poll, EnvironmentPreparedResult},
    service::{Blocked, EnvironmentPreparationService},
    status::EnvironmentPreparationStage as Stage,
};
use std::sync::Arc;

impl EnvironmentPreparationService {
    /// 不打开文件、不join、不睡眠；Busy/Idle不表示CPU资产或GPU候选已经完成。
    pub fn try_poll(&mut self) -> Poll {
        self.pump()
    }

    pub fn pump(&mut self) -> Poll {
        if self
            .retirement
            .as_ref()
            .is_some_and(|job| job.is_terminal())
        {
            self.retirement = None;
        }
        let mut event = self.collect_one();
        self.dispatch_retirement();
        if self.heavy.is_none() && !self.mailbox.has_result() {
            let dispatch = self.dispatch_heavy();
            if matches!(event, Poll::Idle | Poll::Busy) && !matches!(dispatch, Poll::Idle) {
                event = dispatch;
            }
        }
        event
    }

    fn collect_one(&mut self) -> Poll {
        let Some(heavy) = self.heavy.as_ref() else {
            return Poll::Idle;
        };
        if !heavy.handle.is_terminal() {
            return Poll::Busy;
        }
        // terminal在真实Job析构之后才发布；自有H和空owner已退出，延期快照不含自有退款。
        let message = match self.mailbox.try_take() {
            Ok(message) => message,
            Err(()) => return Poll::Busy,
        };
        let heavy = self.heavy.take().expect("刚观察heavy存在");
        let Some(message) = message else {
            self.retirement_probe_pending = true;
            let handle = EnvironmentPreparationHandle(heavy.request);
            if handle.cancel_requested() {
                handle.0.stage.set(Stage::Cancelled);
                self.counters.cancelled = self.counters.cancelled.saturating_add(1);
                return Poll::Cancelled { handle };
            }
            handle.0.stage.set(Stage::Failed);
            return Poll::Failed {
                handle,
                error: EnvironmentPreparationError::WorkerExitedWithoutResult,
            };
        };
        debug_assert!(Arc::ptr_eq(&heavy.request, &message.request));
        self.consume(message)
    }

    fn consume(&mut self, mut message: WorkerMessage) -> Poll {
        message.timings.poll_delay_us = message.ready_at.elapsed().as_secs_f64() * 1e6;
        self.last_timings = Some(message.timings.clone());
        self.retirement_probe_pending = true;
        let handle = EnvironmentPreparationHandle(message.request);
        if !self.is_latest(&handle) {
            // registry仍持真实asset；丢过期结果只丢一个clone，最后大数组由退休worker释放。
            drop(message.outcome);
            handle.0.stage.set(Stage::Cancelled);
            self.counters.cancelled = self.counters.cancelled.saturating_add(1);
            return Poll::Cancelled { handle };
        }
        match message.outcome {
            WorkerOutcome::Prepared(asset) => {
                self.counters.completed = self.counters.completed.saturating_add(1);
                Poll::Prepared(EnvironmentPreparedResult {
                    handle,
                    asset,
                    timings: message.timings,
                })
            }
            WorkerOutcome::Deferred { reason, required } => {
                self.queued = Some(handle.0.clone());
                self.blocked = Some(Blocked {
                    generation: handle.generation(),
                    used: self.memory.used_bytes(),
                    required,
                });
                self.defer_once(handle, reason)
            }
            WorkerOutcome::Failed(error) => Poll::Failed { handle, error },
            WorkerOutcome::Cancelled => {
                self.counters.cancelled = self.counters.cancelled.saturating_add(1);
                Poll::Cancelled { handle }
            }
        }
    }

    pub(super) fn defer_once(
        &mut self,
        handle: EnvironmentPreparationHandle,
        reason: EnvironmentPreparationDeferReason,
    ) -> Poll {
        handle.0.stage.set(Stage::Deferred);
        if self.reported_defer == Some(reason) {
            return Poll::Busy;
        }
        self.reported_defer = Some(reason);
        Poll::Deferred { handle, reason }
    }
}
