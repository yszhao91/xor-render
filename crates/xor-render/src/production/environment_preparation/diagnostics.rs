//! HOST值是受控容量账本，非RSS；锁Busy保持保守owner数量，不伪报drained。
use super::{
    config::ENVIRONMENT_PREPARATION_MAX_OWNERS, service::EnvironmentPreparationService,
    timings::EnvironmentPreparationTimings,
};

#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentPreparationDiagnostics {
    pub heavy_pending: bool,
    pub queued_pending: bool,
    pub result_pending: bool,
    pub retirement_pending: bool,
    pub control_live_bytes: u64,
    pub control_owner_count: u32,
    /// 固定control、worker包络和实际source票据全部计入。
    pub tracked_live_bytes: u64,
    /// Ready且无外部clone可退休的源，以及已退休调度中的源。
    pub tracked_retired_bytes: u64,
    /// 登记owner含尚在probe的保留槽；不可等同已完成源数。
    pub tracked_source_count: u32,
    pub registry_observation_available: bool,
    pub budget_bytes: u64,
    /// 当前延期工作包络，未重复加现有live/control；不是预测可用退款。
    pub deferred_required_bytes: u64,
    /// 真实获准的重job数，含后续延期/取消；不包括退休job。
    pub submitted_jobs: u64,
    /// 最新有效PreparedCpu结果数，不能当作所有DetachedJobState::Completed的数量。
    pub completed_jobs: u64,
    pub cancelled_jobs: u64,
    pub rejected_requests: u64,
    pub last_timings: Option<EnvironmentPreparationTimings>,
}

impl EnvironmentPreparationService {
    pub fn diagnostics(&self) -> EnvironmentPreparationDiagnostics {
        let stats = self.registry.try_stats();
        EnvironmentPreparationDiagnostics {
            heavy_pending: self.heavy.is_some(),
            queued_pending: self.queued.is_some(),
            result_pending: self.mailbox.has_result(),
            retirement_pending: self.retirement.is_some(),
            control_live_bytes: self.control.bytes(),
            control_owner_count: self.control.owners(),
            tracked_live_bytes: self.memory.used_bytes(),
            tracked_retired_bytes: stats.as_ref().map_or(0, |stats| {
                stats
                    .ready_to_retire_bytes
                    .saturating_add(stats.retiring_bytes)
            }),
            tracked_source_count: stats
                .as_ref()
                .map_or(ENVIRONMENT_PREPARATION_MAX_OWNERS, |stats| {
                    stats.owner_count as u32
                }),
            registry_observation_available: stats.is_some(),
            budget_bytes: self.memory.limit_bytes(),
            deferred_required_bytes: self.blocked.as_ref().map_or(0, |blocked| blocked.required),
            submitted_jobs: self.counters.submitted,
            completed_jobs: self.counters.completed,
            cancelled_jobs: self.counters.cancelled,
            rejected_requests: self.counters.rejected,
            last_timings: self.last_timings.clone(),
        }
    }
}
