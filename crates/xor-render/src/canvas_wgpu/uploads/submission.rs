//! 上传日志按同一队列的真实提交回执分界。完成、回收和取消仍归原 CompletionGuard。
use super::{FrameUploads, PendingUploads};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

/// 每个可提交的 Canvas 独有一份标记。不保存资源、帧或设备，避免阻止 GPU 退役。
#[derive(Clone, Default)]
pub(in crate::canvas_wgpu) struct UploadTicket(Arc<AtomicBool>);

impl UploadTicket {
    pub(in crate::canvas_wgpu) fn is_submitted(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    /// 仅由已核对 Context 的共同帧参与者在 Queue::submit 成功后调用，不能当成执行完成。
    pub(in crate::canvas_wgpu) fn submitted(self, _receipt: &xor_gpu::GpuFrameSubmission) {
        self.0.store(true, Ordering::Release);
    }
}

fn first_unconfirmed<'a>(
    tickets: impl DoubleEndedIterator<Item = Option<&'a UploadTicket>> + ExactSizeIterator,
) -> usize {
    // 每个提交的命令都包含先前未确认补丁的完整重放，因此其回执证明整个前缀已入队。
    let mut tickets = tickets;
    tickets
        .rposition(|ticket| ticket.is_some_and(|t| t.0.load(Ordering::Acquire)))
        .map_or(0, |last| last + 1)
}

impl FrameUploads<'_> {
    /// 在第一次费用/帧图查询之前固定边界。即使另一线程此时提交，图和命令也不会分歧。
    pub(in crate::canvas_wgpu) fn track_submission(&mut self, ticket: UploadTicket) {
        let start = first_unconfirmed(self.pool.pending.iter().map(|p| p.submission.as_ref()));
        self.tracked = Some((ticket, start));
    }

    /// 只读当前帧的信号，避免把已编码但尚未提交的 GPU 输出作为缓存来源。
    pub(in crate::canvas_wgpu) fn recording_ticket(&self) -> Option<UploadTicket> {
        self.tracked.as_ref().map(|(ticket, _)| ticket.clone())
    }

    pub(super) fn replay_log(&self) -> &[PendingUploads] {
        let start = self.tracked.as_ref().map_or(0, |(_, start)| *start);
        &self.pool.pending[start..]
    }
}

#[test]
fn only_a_real_submission_can_cover_a_prefix_and_the_plan_is_stable() {
    let a = UploadTicket::default();
    let b = UploadTicket::default();
    let c = UploadTicket::default();
    let snapshot = || first_unconfirmed([None, Some(&a), Some(&b), Some(&c), None].into_iter());
    assert_eq!(snapshot(), 0);
    // a 未提交，b 的命令携带 a 的重放。c 和末尾未追踪项依然要复制。
    b.0.store(true, Ordering::Release);
    let frozen = snapshot();
    assert_eq!(frozen, 3);
    c.0.store(true, Ordering::Release);
    assert_eq!(snapshot(), 4);
    assert_eq!(frozen, 3);
    assert_eq!(first_unconfirmed([Some(&b)].into_iter()), 1);
    assert_eq!(first_unconfirmed([None].into_iter()), 0);
}
