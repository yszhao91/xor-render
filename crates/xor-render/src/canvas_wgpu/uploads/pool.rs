//! 有限的暂存资源分配；GPU 完成后回收，不在热路径等待或回读场景数据。

use super::*;
use crate::canvas_wgpu::CanvasRenderError;
use std::time::Duration;

const IDLE_CACHE_TARGET_BYTES: u64 = 64 * 1024 * 1024;
const IDLE_CACHE_MAX_AGE: Duration = Duration::from_secs(5);

impl FrameUploadPool {
    /// 只观察原帧拥有的纯读票据数量，不创建额外资源owner或干扰收费。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn test_last_read_resource_count(&self) -> usize {
        self.pending
            .last()
            .map_or(0, |pending| pending._read_resources.len())
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn test_pending_transfer_count(&self) -> usize {
        self.pending
            .iter()
            .map(|pending| pending.frame.transfers.len())
            .sum()
    }
    pub(in crate::canvas_wgpu) fn new(
        device: &wgpu::Device,
        limit: u64,
        max_pending_frames: u32,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        let (patch_sender, patch_receiver) = mpsc::channel();
        Self {
            device: device.clone(),
            free: Vec::new(),
            sender,
            receiver,
            reserved: Arc::new(AtomicU64::new(0)),
            limit,
            max_chunk: copy_chunk_limit(device.limits().max_buffer_size),
            pending: Vec::new(),
            max_pending_frames,
            rebuild_required: false,
            scatter: None,
            free_patch: Vec::new(),
            patch_sender,
            patch_receiver,
            lease_index_cache: None,
        }
    }

    pub(in crate::canvas_wgpu) fn begin(
        &mut self,
        device: &wgpu::Device,
    ) -> Result<FrameUploads<'_>, CanvasRenderError> {
        device
            .poll(wgpu::PollType::Poll)
            .map_err(|error| CanvasRenderError::UploadPollingFailed(error.to_string()))?;
        // 按编码顺序提交时，任一完成帧已在 GPU 上重放所有更早的未完成补丁。
        if let Some(index) = self
            .pending
            .iter()
            .rposition(|pending| pending.frame.state.load(Ordering::Acquire) == 1)
        {
            self.pending.drain(..=index);
        }
        // 原命令已取消时，其纯读资源不再需要保留；后续帧仍可能重放 Copy 日志。
        // guard 自身持有独立 Arc，取消析构期间也不会提前释放它正在退役的凭证。
        for pending in &mut self.pending {
            if pending.frame.state.load(Ordering::Acquire) == 2
                && !pending._read_resources.is_empty()
            {
                pending._read_resources = Arc::new(Vec::new());
            }
        }
        let scene_rebuild_required = self.all_pending_canceled();
        if scene_rebuild_required {
            self.pending.clear();
            self.rebuild_required = true;
        }
        // 上述退役可能刚发出 map_async；第二次非阻塞轮询接收已完成块。
        device
            .poll(wgpu::PollType::Poll)
            .map_err(|error| CanvasRenderError::UploadPollingFailed(error.to_string()))?;
        let now = web_time::Instant::now();
        self.free.extend(self.receiver.try_iter().map(|mut chunk| {
            chunk.idle_since = now;
            chunk
        }));
        self.free_patch
            .extend(self.patch_receiver.try_iter().map(|mut chunk| {
                chunk.idle_since = now;
                chunk
            }));
        self.trim_idle_cache(now);
        if self.pending.len() >= self.max_pending_frames as usize {
            return Err(CanvasRenderError::UploadFrameLimitExceeded {
                max_frames: self.max_pending_frames,
            });
        }
        let rebuild_required = self.rebuild_required;
        let leases = FrameLeaseSet::new(self.lease_index_cache.take());
        Ok(FrameUploads {
            environment_programs: Vec::new(),
            author_programs: Vec::new(),
            pool: self,
            tracked: None,
            tail_reserve: 0,
            chunks: Vec::new(),
            bytes: 0,
            copy_commands: 0,
            transfers: Vec::new(),
            leases,
            patch: None,
            scatter_dispatches: 0,
            scatter_written_bytes: 0,
            replayed_scatter_dispatches: 0,
            dependencies: Vec::new(),
            replayed_bytes: 0,
            replayed_commands: 0,
            scene_rebuild_required: rebuild_required,
        })
    }

    pub(super) fn allocate(
        &mut self,
        device: &wgpu::Device,
        capacity: u64,
    ) -> Result<Chunk, CanvasRenderError> {
        let mut reserved = self.reserved.load(Ordering::Relaxed);
        if let Some(index) = super::selection::choose_idle_chunk(
            self.free.iter().map(|chunk| chunk.capacity),
            capacity,
            reserved,
            self.limit,
        ) {
            return Ok(self.free.swap_remove(index));
        }
        // 只能释放已完成且没有编码读者的空闲块；在途块由回调持有。
        while reserved.saturating_add(capacity) > self.limit && !self.free.is_empty() {
            drop(self.free.pop());
            reserved = self.reserved.load(Ordering::Relaxed);
        }
        while reserved.saturating_add(capacity) > self.limit && !self.free_patch.is_empty() {
            drop(self.free_patch.pop());
            reserved = self.reserved.load(Ordering::Relaxed);
        }
        if reserved.saturating_add(capacity) > self.limit {
            return Err(CanvasRenderError::UploadBudgetExceeded {
                requested_bytes: capacity,
                reserved_bytes: reserved,
                max_bytes: self.limit,
            });
        }
        self.reserved.fetch_add(capacity, Ordering::Relaxed);
        Ok(Chunk {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Xor frame-owned upload staging"),
                size: capacity,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::MAP_WRITE,
                mapped_at_creation: true,
            }),
            capacity,
            reserved: self.reserved.clone(),
            idle_since: web_time::Instant::now(),
        })
    }

    /// 只裁剪已完成且超过闲置期限的缓存；在途资源仍由提交完成回调持有。
    fn trim_idle_cache(&mut self, now: web_time::Instant) {
        let Some(stale_before) = now.checked_sub(IDLE_CACHE_MAX_AGE) else {
            return;
        };
        let mut idle_bytes = self
            .free
            .iter()
            .map(|chunk| chunk.capacity)
            .sum::<u64>()
            .saturating_add(
                self.free_patch
                    .iter()
                    .map(|chunk| chunk.capacity)
                    .sum::<u64>(),
            );
        while idle_bytes > IDLE_CACHE_TARGET_BYTES {
            let regular = self
                .free
                .iter()
                .enumerate()
                .map(|(index, chunk)| (index, chunk.idle_since));
            let patches = self
                .free_patch
                .iter()
                .enumerate()
                .map(|(index, chunk)| (index, chunk.idle_since));
            let Some((is_patch, index)) =
                oldest_stale_idle_candidate(regular, patches, stale_before)
            else {
                break;
            };
            let released = if is_patch {
                self.free_patch.swap_remove(index).capacity
            } else {
                self.free.swap_remove(index).capacity
            };
            idle_bytes = idle_bytes.saturating_sub(released);
        }
    }
}

fn oldest_stale_idle_candidate(
    regular: impl Iterator<Item = (usize, web_time::Instant)>,
    patches: impl Iterator<Item = (usize, web_time::Instant)>,
    stale_before: web_time::Instant,
) -> Option<(bool, usize)> {
    regular
        .map(|(index, idle_since)| (idle_since, false, index))
        .chain(patches.map(|(index, idle_since)| (idle_since, true, index)))
        .filter(|(idle_since, _, _)| *idle_since <= stale_before)
        .min_by_key(|(idle_since, _, _)| *idle_since)
        .map(|(_, is_patch, index)| (is_patch, index))
}

/// GPU Copy长度须为4B倍数；奇数设备上限不能成为跨块复制的实际长度。
fn copy_chunk_limit(max_buffer_size: u64) -> u64 {
    let alignment = wgpu::COPY_BUFFER_ALIGNMENT;
    max_buffer_size.min(16 * 1024 * 1024) / alignment * alignment
}

#[cfg(test)]
mod tests {
    use super::{copy_chunk_limit, oldest_stale_idle_candidate};
    use web_time::{Duration, Instant};

    #[test]
    fn odd_device_limit_cannot_form_an_unaligned_copy_chunk() {
        for (limit, expected) in [(0, 0), (3, 0), (4, 4), (3001, 3000), (3004, 3004)] {
            assert_eq!(copy_chunk_limit(limit), expected);
        }
        assert_eq!(copy_chunk_limit(u64::MAX), 16 * 1024 * 1024);
    }

    #[test]
    fn idle_cache_selects_only_the_oldest_expired_chunk_across_pools() {
        let now = Instant::now();
        let stale_before = now - Duration::from_secs(5);
        let candidates = oldest_stale_idle_candidate(
            [(0, now - Duration::from_secs(9)), (1, now)].into_iter(),
            [(0, now - Duration::from_secs(7))].into_iter(),
            stale_before,
        );
        assert_eq!(candidates, Some((false, 0)));

        let no_expired_chunks = oldest_stale_idle_candidate(
            [(0, now - Duration::from_secs(4))].into_iter(),
            [(0, now - Duration::from_secs(1))].into_iter(),
            stale_before,
        );
        assert_eq!(no_expired_chunks, None);
    }
}
