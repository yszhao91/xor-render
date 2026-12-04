//! 同Context序号与提交临界区；只追踪活参与者身份，不保存第二份Scene。
use super::GpuFrameSubmitError;
use std::{
    any::Any,
    collections::HashMap,
    sync::{
        Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
};

/// 浏览器GPU句柄只属于当前执行线程；原生仍由wgpu合同强制Send+Sync。
pub(super) trait FrameOwner: Any + wgpu::WasmNotSendSync {}
impl<T: Any + wgpu::WasmNotSendSync> FrameOwner for T {}
pub(super) type ParticipantOwner = dyn FrameOwner;
pub(super) struct SubmittedOwner {
    pub owner: Weak<ParticipantOwner>,
    pub claim: u64,
}
#[derive(Default)]
pub(super) struct SubmissionState {
    pub sequence: u64,
    pub owners: HashMap<usize, SubmittedOwner>,
}
pub(crate) struct ContextFrameState {
    next_claim: AtomicU64,
    pub(super) submission: Mutex<SubmissionState>,
}
impl Default for ContextFrameState {
    fn default() -> Self {
        Self {
            next_claim: AtomicU64::new(1),
            submission: Mutex::default(),
        }
    }
}
impl ContextFrameState {
    pub(super) fn claim(&self) -> Result<u64, GpuFrameSubmitError> {
        self.next_claim
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
                next.checked_add(1)
            })
            .map_err(|_| GpuFrameSubmitError::SequenceExhausted)
    }
}
