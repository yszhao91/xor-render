//! 宿主只推进有界描述符/结果；共享池由应用组合根持有，服务不会创建或join线程。
use super::{
    config::{
        EnvironmentPreparationConfig, ENVIRONMENT_PREPARATION_CONTROL_BYTES,
        ENVIRONMENT_PREPARATION_MAX_OWNERS,
    },
    control::ControlAccount,
    error::{EnvironmentPreparationDeferReason, EnvironmentPreparationError},
    handle::{EnvironmentPreparationHandle, RequestState, Scope},
    mailbox::Mailbox,
    memory::HostMemory,
    request::EnvironmentPrepareRequest,
    retirement::OwnerRegistry,
    status::EnvironmentPreparationStage,
    timings::EnvironmentPreparationTimings,
};
use std::sync::{Arc, Weak};
use xor_job::{DetachedJobHandle, JobExecutor};

pub(super) struct Heavy {
    pub handle: DetachedJobHandle,
    pub request: Arc<RequestState>,
}
pub(super) struct Blocked {
    pub generation: u64,
    pub used: u64,
    pub required: u64,
}
#[derive(Default)]
pub(super) struct Counters {
    pub submitted: u64,
    pub completed: u64,
    pub cancelled: u64,
    pub rejected: u64,
}

/// 真实HDR CPU准备服务。new不创建任务池；宿主必须保持传入executor的强Arc。
/// 退出先丢Canvas/目录/结果，再close并pump到drained，最后在退出路径关闭共享池。
pub struct EnvironmentPreparationService {
    pub(super) jobs: Weak<dyn JobExecutor>,
    pub(super) scope: Arc<Scope>,
    pub(super) control: Arc<ControlAccount>,
    pub(super) memory: HostMemory,
    pub(super) registry: OwnerRegistry,
    pub(super) mailbox: Arc<Mailbox>,
    pub(super) latest: Option<Arc<RequestState>>,
    pub(super) queued: Option<Arc<RequestState>>,
    pub(super) heavy: Option<Heavy>,
    pub(super) retirement: Option<DetachedJobHandle>,
    pub(super) blocked: Option<Blocked>,
    pub(super) reported_defer: Option<EnvironmentPreparationDeferReason>,
    pub(super) next_generation: u64,
    pub(super) closed: bool,
    pub(super) retirement_probe_pending: bool,
    pub(super) counters: Counters,
    pub(super) last_timings: Option<EnvironmentPreparationTimings>,
}

impl EnvironmentPreparationService {
    pub fn new(
        jobs: Arc<dyn JobExecutor>,
        config: EnvironmentPreparationConfig,
    ) -> Result<Self, EnvironmentPreparationError> {
        if jobs.is_stopping() {
            return Err(EnvironmentPreparationError::JobSystemUnavailable);
        }
        // 固定控制预留不能被请求吃满：有限索引、唯一worker/消息及诊断String余量都先计入。
        let fixed = std::mem::size_of::<Self>()
            + std::mem::size_of::<super::worker::WorkerJob>()
            + std::mem::size_of::<super::mailbox::Mailbox>()
            + std::mem::size_of::<ControlAccount>()
            + std::mem::size_of::<super::mailbox::WorkerMessage>()
            + ENVIRONMENT_PREPARATION_MAX_OWNERS as usize * std::mem::size_of::<usize>()
            + 1024;
        if fixed as u64 > super::config::CONTROL_BASELINE_BYTES {
            return Err(EnvironmentPreparationError::ControlLimit {
                required_bytes: fixed as u64,
                limit_bytes: super::config::CONTROL_BASELINE_BYTES,
            });
        }
        let memory = HostMemory::new(config.host_budget_bytes);
        let control_charge = memory
            .reserve(ENVIRONMENT_PREPARATION_CONTROL_BYTES)
            .map_err(super::memory_error::map)?
            .into_lease();
        Ok(Self {
            jobs: Arc::downgrade(&jobs),
            scope: Arc::new(Scope),
            control: ControlAccount::new(control_charge),
            memory,
            registry: OwnerRegistry::new(ENVIRONMENT_PREPARATION_MAX_OWNERS as usize),
            mailbox: Mailbox::new(),
            latest: None,
            queued: None,
            heavy: None,
            retirement: None,
            blocked: None,
            reported_defer: None,
            next_generation: 1,
            closed: false,
            retirement_probe_pending: false,
            counters: Counters::default(),
            last_timings: None,
        })
    }

    /// 只验证有限描述符；拒绝时旧latest/worker不变，不访问文件。
    pub fn request(
        &mut self,
        data: EnvironmentPrepareRequest,
    ) -> Result<EnvironmentPreparationHandle, EnvironmentPreparationError> {
        let prepared = (|| {
            if self.closed {
                return Err(EnvironmentPreparationError::ServiceClosed);
            }
            let next = self
                .next_generation
                .checked_add(1)
                .ok_or(EnvironmentPreparationError::GenerationExhausted)?;
            let bytes = data.control_bytes()?;
            let control = self.control.reserve(bytes)?;
            let state = RequestState::new(self.scope.clone(), self.next_generation, data, control);
            Ok((next, state))
        })();
        let (next, state) = match prepared {
            Ok(value) => value,
            Err(error) => {
                self.counters.rejected = self.counters.rejected.saturating_add(1);
                return Err(error);
            }
        };
        if let Some(old) = &self.latest {
            old.cancel();
        }
        if let Some(old) = self.queued.take() {
            old.stage.set(EnvironmentPreparationStage::Cancelled);
        }
        if let Some(old) = &self.heavy {
            old.handle.request_cancel();
        }
        self.next_generation = next;
        self.latest = Some(state.clone());
        self.queued = Some(state.clone());
        self.blocked = None;
        self.reported_defer = None;
        Ok(EnvironmentPreparationHandle(state))
    }

    /// Running取消只合作请求；旧工作仍占唯一heavy，直至实际terminal。
    pub fn cancel(&mut self, handle: &EnvironmentPreparationHandle) -> bool {
        if !handle.same_scope(&self.scope) {
            return false;
        }
        handle.0.cancel();
        if self
            .queued
            .as_ref()
            .is_some_and(|value| Arc::ptr_eq(value, &handle.0))
        {
            self.queued
                .take()
                .expect("匹配queued存在")
                .stage
                .set(EnvironmentPreparationStage::Cancelled);
            self.blocked = None;
        }
        if let Some(heavy) = &self.heavy {
            if Arc::ptr_eq(&heavy.request, &handle.0) {
                heavy.handle.request_cancel();
            }
        }
        self.retirement_probe_pending = true;
        true
    }
    pub fn is_latest(&self, handle: &EnvironmentPreparationHandle) -> bool {
        !self.closed
            && handle.same_scope(&self.scope)
            && !handle.cancel_requested()
            && self
                .latest
                .as_ref()
                .is_some_and(|value| Arc::ptr_eq(value, &handle.0))
    }
    /// 不等待任务；关闭后继续pump退休，drained才允许退出阶段丢服务/最后池引用。
    pub fn close(&mut self) {
        self.closed = true;
        if let Some(latest) = self.latest.take() {
            latest.cancel();
        }
        if let Some(queued) = self.queued.take() {
            queued.stage.set(EnvironmentPreparationStage::Cancelled);
        }
        if let Some(heavy) = &self.heavy {
            heavy.handle.request_cancel();
        }
        self.registry.close();
        self.blocked = None;
        self.retirement_probe_pending = true;
    }
    /// 交互路径仅观察原子/当前槽；close路径还用try观察registry，不等待任何锁。
    pub fn is_pending(&self) -> bool {
        self.queued.is_some()
            || self.heavy.is_some()
            || self.mailbox.has_result()
            || self.retirement.is_some()
            || self.retirement_probe_pending
            || if self.closed {
                !self.registry.is_empty()
            } else {
                self.registry.try_stats().is_none_or(|stats| {
                    stats.ready_to_retire_bytes != 0 || stats.retiring_bytes != 0
                })
            }
    }
}
