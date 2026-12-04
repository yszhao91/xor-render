//! 独立任务保留有界在途计数和共享原子状态，不增长旧完成身份表。
use std::{
    fmt,
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering},
        Arc,
    },
};

/// 排队、执行和析构中的独立任务合计上限。
pub const MAX_DETACHED_JOBS: usize = 64;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DetachedJobState {
    Queued,
    Running,
    Completed,
    CancelledBeforeRun,
    Failed,
}
impl DetachedJobState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::CancelledBeforeRun | Self::Failed
        )
    }
}
pub(super) struct DetachedState {
    id: u64,
    state: AtomicU8,
    cancel: AtomicBool,
}
impl DetachedState {
    pub(super) fn new(id: u64) -> Arc<Self> {
        Arc::new(Self {
            id,
            state: AtomicU8::new(0),
            cancel: AtomicBool::new(false),
        })
    }
    pub(super) fn set(&self, state: DetachedJobState) {
        self.state.store(state as u8, Ordering::Release);
    }
    pub(super) fn cancel_requested(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
}
/// 句柄析构不取消工作、不退款；任务执行体持有真正的状态所有者。
#[derive(Clone)]
pub struct DetachedJobHandle(pub(super) Arc<DetachedState>);
impl DetachedJobHandle {
    pub fn id(&self) -> u64 {
        self.0.id
    }
    pub fn state(&self) -> DetachedJobState {
        match self.0.state.load(Ordering::Acquire) {
            0 => DetachedJobState::Queued,
            1 => DetachedJobState::Running,
            2 => DetachedJobState::Completed,
            3 => DetachedJobState::CancelledBeforeRun,
            _ => DetachedJobState::Failed,
        }
    }
    /// 只发布合作请求；运行任务不会因此伪装成已退出。
    pub fn request_cancel(&self) {
        self.0.cancel.store(true, Ordering::Release);
    }
    pub fn cancel_requested(&self) -> bool {
        self.0.cancel_requested()
    }
    pub fn is_terminal(&self) -> bool {
        self.state().is_terminal()
    }
}
impl fmt::Debug for DetachedJobHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DetachedJobHandle")
            .field("id", &self.id())
            .field("state", &self.state())
            .field("cancel_requested", &self.cancel_requested())
            .finish()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrySubmitErrorKind {
    Stopping,
    Busy,
    Capacity,
    IdExhausted,
}
/// 所有拒绝归还原任务，调用者可以保留真实资源与额度后稍后重试。
pub enum TrySubmitError<J> {
    Stopping(J),
    Busy(J),
    Capacity(J),
    IdExhausted(J),
}
impl<J> TrySubmitError<J> {
    pub fn kind(&self) -> TrySubmitErrorKind {
        match self {
            Self::Stopping(_) => TrySubmitErrorKind::Stopping,
            Self::Busy(_) => TrySubmitErrorKind::Busy,
            Self::Capacity(_) => TrySubmitErrorKind::Capacity,
            Self::IdExhausted(_) => TrySubmitErrorKind::IdExhausted,
        }
    }
    pub fn into_job(self) -> J {
        match self {
            Self::Stopping(j) | Self::Busy(j) | Self::Capacity(j) | Self::IdExhausted(j) => j,
        }
    }
    pub(super) fn from_kind(kind: TrySubmitErrorKind, job: J) -> Self {
        match kind {
            TrySubmitErrorKind::Stopping => Self::Stopping(job),
            TrySubmitErrorKind::Busy => Self::Busy(job),
            TrySubmitErrorKind::Capacity => Self::Capacity(job),
            TrySubmitErrorKind::IdExhausted => Self::IdExhausted(job),
        }
    }
}
impl<J> fmt::Debug for TrySubmitError<J> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TrySubmitError").field(&self.kind()).finish()
    }
}
