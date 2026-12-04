//! GPU Buffer与原收费票据成对；只有submitted发布不可变baseline。
use super::{
    bindings::TemporalBindingsSnapshot,
    budget::TemporalLayout,
    view_key::{FrameHistoryKey, TemporalView},
};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::DeferredStaging};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64},
};

#[derive(Clone, Debug)]
pub(super) struct OwnedBuffer {
    pub buffer: wgpu::Buffer,
    pub lease: ResourceLease,
}
impl OwnedBuffer {
    pub(super) fn new(
        device: &wgpu::Device,
        label: &str,
        lease: ResourceLease,
        usage: wgpu::BufferUsages,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: lease.bytes(),
            usage,
            mapped_at_creation: false,
        });
        Self { buffer, lease }
    }
}
pub(super) struct TemporalSnapshot {
    pub rows: OwnedBuffer,
    pub key: FrameHistoryKey,
    pub views: Vec<TemporalView>,
    pub color: Option<super::color::ColorSnapshot>,
    pub skin: Option<super::super::skinning::history::SkinSnapshot>,
}
pub(super) struct SubmittedSnapshot {
    pub snapshot: Arc<TemporalSnapshot>,
    pub sequence: u64,
    pub claim: u64,
}
/// 这是提交状态owner，不保存第二份作者Scene或CPU previous模型镜像。
#[derive(Default)]
pub(in crate::canvas_wgpu) struct TemporalSubmittedState {
    pub(super) last: Mutex<Option<SubmittedSnapshot>>,
    pub(super) raw_epoch: AtomicU64,
    pub(super) wind_last: Mutex<Option<super::super::wind::ownership::WindSnapshot>>,
    pub(super) raw_exhausted: AtomicBool,
    /// 仅合同验证一次真实prepare拒绝；不进入公共接口或生产状态。
    #[cfg(test)]
    pub(super) fail_next_prepare: AtomicBool,
}
pub(super) struct MotionCandidate {
    pub snapshot: TemporalSnapshot,
    pub bindings: TemporalBindingsSnapshot,
    pub staging: Option<DeferredStaging>,
    pub capture: Option<OwnedBuffer>,
    pub layout: TemporalLayout,
    pub lod_sources: u32,
    pub capture_params: [u32; 4],
    pub captured: bool,
    pub color: Option<super::color::ColorCandidate>,
    pub skin: Option<super::super::skinning::history::SkinHistoryCandidate>,
}
pub(super) enum PendingFrame {
    Gap,
    Motion(Box<MotionCandidate>),
}
pub(in crate::canvas_wgpu::scene) struct TemporalState {
    pub(super) submitted: Arc<TemporalSubmittedState>,
    pub(super) catalog_epoch: u64,
    pub(super) color_epoch: u64,
    pub(super) pending: Option<PendingFrame>,
    pub(super) capture_program: Option<Arc<super::capture::TemporalCaptureProgram>>,
}
impl TemporalSubmittedState {
    pub(in crate::canvas_wgpu::scene) fn raw_epoch_value(&self) -> u64 {
        self.raw_epoch.load(std::sync::atomic::Ordering::Acquire)
    }
}
impl Default for TemporalState {
    fn default() -> Self {
        Self {
            submitted: Arc::new(TemporalSubmittedState::default()),
            catalog_epoch: 1,
            color_epoch: 1,
            pending: None,
            capture_program: None,
        }
    }
}
