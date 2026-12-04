//! 候选余量复用 prepare 的块选择模拟；不提前退还旧读者或驱逐空闲块。
use super::super::{FrameUploads, reservation};

impl FrameUploads<'_> {
    /// 返回可与其它域完整需求共同 prepare 的增量；至多64次只读容量模拟。
    /// 空闲映射块可复用，已编码/未完成帧仍按原 reserved 收费。
    pub(in crate::canvas_wgpu) fn available_texture_streaming_staging_bytes(
        &self,
        other_required: u64,
        requested_streaming_bound: u64,
    ) -> u64 {
        let mut idle = self
            .pool
            .free
            .iter()
            .map(|c| c.capacity)
            .collect::<Vec<_>>();
        let current = if self.bytes == 0 {
            idle.extend(self.chunks.iter().map(|(c, _)| c.capacity));
            0
        } else {
            self.capacity()
        };
        let patch = self
            .pool
            .free_patch
            .iter()
            .map(|c| c.capacity)
            .collect::<Vec<_>>();
        let accepts = |extra: u64| {
            let Some(required) = other_required.checked_add(extra) else {
                return false;
            };
            let Ok(required) = reservation::required_with_tail(
                required,
                self.tail_reserve,
                self.reserved(),
                self.pool.limit,
            ) else {
                return false;
            };
            // 与 prepare 的早返回相同；否则使用其完全相同的真实块选择模型。
            self.capacity() >= required
                || reservation::Reservation {
                    required,
                    current,
                    idle: &idle,
                    idle_patch: &patch,
                    reserved: self.reserved(),
                    limit: self.pool.limit,
                    max_chunk: self.pool.max_chunk,
                }
                .check()
                .is_ok()
        };
        if !accepts(0) {
            return 0;
        }
        if accepts(requested_streaming_bound) {
            return requested_streaming_bound;
        }
        let (mut low, mut high) = (0, requested_streaming_bound);
        // 只返回已经模拟成功的 low；即使不同空闲块造成台阶也不假称绝对最大值。
        for _ in 0..62 {
            if high - low <= 1 {
                break;
            }
            let middle = low + (high - low) / 2;
            if accepts(middle) {
                low = middle
            } else {
                high = middle
            }
        }
        low
    }
}
