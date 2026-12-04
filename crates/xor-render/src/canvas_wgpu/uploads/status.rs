//! 原上传状态的只读观察；取消资格与begin恢复使用同一个谓词。
use super::*;

impl FrameUploadPool {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn test_resource_limit(&self) -> u64 {
        self.limit
    }

    /// 固定64条/类观察上限；原pending状态0必须保留encode/submit歧义。
    pub(in crate::canvas_wgpu) fn resource_snapshot(
        &self,
    ) -> crate::production::UploadResourceSnapshot {
        let mut out = crate::production::UploadResourceSnapshot {
            live_charged_bytes: self.reserved.load(Ordering::Acquire),
            limit_bytes: self.limit,
            pending_frames: self.pending.len() as u64,
            observed_pending_frames: self.pending.len().min(64) as u32,
            idle_buffer_bytes_lower_bound: self
                .free
                .iter()
                .take(64)
                .map(|v| v.capacity)
                .sum::<u64>()
                + self
                    .free_patch
                    .iter()
                    .take(64)
                    .map(|v| v.capacity)
                    .sum::<u64>(),
            idle_sample_complete: self.free.len() <= 64 && self.free_patch.len() <= 64,
            ..Default::default()
        };
        for frame in self.pending.iter().take(64) {
            match frame.frame.state.load(Ordering::Acquire) {
                0 => out.encoded_or_submitted_unfinished += 1,
                1 => out.completed_awaiting_retirement += 1,
                2 => out.canceled_awaiting_retirement += 1,
                _ => out.unknown_states += 1,
            }
        }
        out
    }

    pub(super) fn all_pending_canceled(&self) -> bool {
        !self.pending.is_empty()
            && self
                .pending
                .iter()
                .all(|pending| pending.frame.state.load(Ordering::Acquire) == 2)
    }

    /// 查询不会清日志或提前回收实际资源；下一begin仍完成原恢复准入。
    pub(in crate::canvas_wgpu) fn scene_recovery_pending(&self) -> bool {
        self.rebuild_required || self.all_pending_canceled()
    }
}
