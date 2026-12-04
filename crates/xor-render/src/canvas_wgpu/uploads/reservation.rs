//! 整次暂存增容先模拟实际块选择；拒绝时不创建 GPU 资源或驱逐空闲块。

use crate::canvas_wgpu::CanvasRenderError;

/// 使用 checked 加法，未来灯表/Compute 参数不能通过溢出绕过整个帧预算。
pub(super) fn required_with_tail(
    required: u64,
    tail: u64,
    reserved: u64,
    limit: u64,
) -> Result<u64, CanvasRenderError> {
    required
        .checked_add(tail)
        .ok_or(CanvasRenderError::UploadBudgetExceeded {
            requested_bytes: u64::MAX,
            reserved_bytes: reserved,
            max_bytes: limit,
        })
}

/// 空闲暂存和补丁可以回收；当前帧/未完成读者的容量始终保留在 reserved 中。
pub(super) struct Reservation<'a> {
    pub required: u64,
    pub current: u64,
    pub idle: &'a [u64],
    pub idle_patch: &'a [u64],
    pub reserved: u64,
    pub limit: u64,
    pub max_chunk: u64,
}

impl Reservation<'_> {
    pub(super) fn check(&self) -> Result<(), CanvasRenderError> {
        let fail = || CanvasRenderError::UploadBudgetExceeded {
            requested_bytes: self.required.saturating_sub(self.current),
            reserved_bytes: self.reserved,
            max_bytes: self.limit,
        };
        if self.current >= self.required {
            return Ok(());
        }
        if self.max_chunk == 0 {
            return Err(fail());
        }
        let mut idle = self.idle.to_vec();
        let mut patch = self.idle_patch.to_vec();
        let mut reserved = self.reserved;
        let mut capacity = self.current;
        while capacity < self.required {
            let remaining = self.required - capacity;
            if idle.is_empty() {
                // 没有候选块后一次算完，避免极端需求导致逐块模拟或计划 Vec 膨胀。
                let complete = remaining / self.max_chunk;
                let tail = remaining % self.max_chunk;
                let extra = complete.checked_mul(self.max_chunk).and_then(|full| {
                    full.checked_add(if tail == 0 { 0 } else { self.chunk_size(tail) })
                });
                let reclaimable = patch
                    .iter()
                    .try_fold(0u64, |sum, item| sum.checked_add(*item));
                let Some((extra, reclaimable)) = extra.zip(reclaimable) else {
                    return Err(fail());
                };
                let live = reserved.saturating_sub(reclaimable);
                return if extra <= self.limit.saturating_sub(live) && live <= self.limit {
                    Ok(())
                } else {
                    Err(fail())
                };
            }
            let size = self.chunk_size(remaining);
            if let Some(index) = super::selection::choose_idle_chunk(
                idle.iter().copied(),
                size,
                reserved,
                self.limit,
            ) {
                capacity = capacity.saturating_add(idle.swap_remove(index));
                continue;
            }
            // 与 allocate 的实际回收顺序一致，不能把后面将复用的块重复算作余量。
            while size > self.limit.saturating_sub(reserved) && !idle.is_empty() {
                reserved = reserved.saturating_sub(idle.pop().unwrap());
            }
            while size > self.limit.saturating_sub(reserved) && !patch.is_empty() {
                reserved = reserved.saturating_sub(patch.pop().unwrap());
            }
            if reserved > self.limit || size > self.limit - reserved {
                return Err(fail());
            }
            reserved += size;
            capacity = capacity.saturating_add(size);
        }
        Ok(())
    }

    fn chunk_size(&self, remaining: u64) -> u64 {
        remaining
            .max(65536)
            .checked_next_power_of_two()
            .unwrap_or(u64::MAX)
            .min(self.max_chunk)
    }
}

#[cfg(test)]
#[path = "reservation_tests.rs"]
mod tests;
