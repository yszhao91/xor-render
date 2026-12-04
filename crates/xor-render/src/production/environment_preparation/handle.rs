//! 请求身份由仍存活的scope Arc与checked generation组成，不以裸数值跨服务比较。
use super::{
    control::ControlLease,
    request::EnvironmentPrepareRequest,
    status::{EnvironmentPreparationStage, Stage},
};
use std::{
    fmt,
    sync::{
        atomic::{AtomicU32, AtomicU64, Ordering},
        Arc,
    },
};
use web_time::Instant;

pub(super) struct Scope;
pub(super) struct RequestState {
    pub scope: Arc<Scope>,
    pub generation: u64,
    pub data: EnvironmentPrepareRequest,
    pub requested: Instant,
    pub stage: Stage,
    cancelled_ns: AtomicU64,
    pub attempts: AtomicU32,
    #[cfg(test)]
    pub test_gate: std::sync::Mutex<Option<Arc<super::tests::support::Gate>>>,
    _control: ControlLease,
}

impl RequestState {
    pub(super) fn new(
        scope: Arc<Scope>,
        generation: u64,
        data: EnvironmentPrepareRequest,
        control: ControlLease,
    ) -> Arc<Self> {
        Arc::new(Self {
            scope,
            generation,
            data,
            requested: Instant::now(),
            stage: Stage::new(),
            cancelled_ns: AtomicU64::new(0),
            attempts: AtomicU32::new(0),
            #[cfg(test)]
            test_gate: std::sync::Mutex::new(None),
            _control: control,
        })
    }
    pub(super) fn cancel(&self) {
        let elapsed = u64::try_from(self.requested.elapsed().as_nanos())
            .unwrap_or(u64::MAX)
            .max(1);
        let _ = self
            .cancelled_ns
            .compare_exchange(0, elapsed, Ordering::AcqRel, Ordering::Acquire);
    }
    pub(super) fn cancelled(&self) -> bool {
        self.cancelled_ns.load(Ordering::Acquire) != 0
    }
    pub(super) fn cancellation_elapsed_us(&self) -> Option<f64> {
        let nanos = self.cancelled_ns.load(Ordering::Acquire);
        (nanos != 0).then(|| {
            (self
                .requested
                .elapsed()
                .as_nanos()
                .saturating_sub(u128::from(nanos))) as f64
                / 1000.0
        })
    }
}

/// 可长期保存的CPU请求观察者；clone共享同一控制票据，不拥有任何GPU句柄。
#[derive(Clone)]
pub struct EnvironmentPreparationHandle(pub(super) Arc<RequestState>);
impl EnvironmentPreparationHandle {
    pub fn generation(&self) -> u64 {
        self.0.generation
    }
    pub fn stage(&self) -> EnvironmentPreparationStage {
        self.0.stage.get()
    }
    /// true只表示取消已被请求，不代表worker已退出或HOST额度已经退还。
    pub fn cancel_requested(&self) -> bool {
        self.0.cancelled()
    }
    pub(super) fn same_scope(&self, scope: &Arc<Scope>) -> bool {
        Arc::ptr_eq(&self.0.scope, scope)
    }
}
impl fmt::Debug for EnvironmentPreparationHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EnvironmentPreparationHandle")
            .field("generation", &self.generation())
            .field("stage", &self.stage())
            .field("cancel_requested", &self.cancel_requested())
            .finish()
    }
}
