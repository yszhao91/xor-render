//! GPU 补丁区和暂存共享总预算；所有重放读者完成/取消后才能进入空闲池。
use crate::canvas_wgpu::initialization::timing::CreationTiming;
use crate::canvas_wgpu::uploads::*;

pub(in crate::canvas_wgpu::uploads) struct PatchChunk {
    pub(super) buffer: wgpu::Buffer,
    pub(in crate::canvas_wgpu::uploads) capacity: u64,
    reserved: Arc<AtomicU64>,
    pub(in crate::canvas_wgpu::uploads) idle_since: web_time::Instant,
}

impl Drop for PatchChunk {
    fn drop(&mut self) {
        self.reserved.fetch_sub(self.capacity, Ordering::Relaxed);
    }
}

pub(in crate::canvas_wgpu::uploads) struct RetiredPatch {
    chunk: Option<PatchChunk>,
    sender: mpsc::Sender<PatchChunk>,
}

impl RetiredPatch {
    pub(in crate::canvas_wgpu::uploads) fn new(
        chunk: PatchChunk,
        sender: mpsc::Sender<PatchChunk>,
    ) -> Self {
        Self {
            chunk: Some(chunk),
            sender,
        }
    }
}

impl Drop for RetiredPatch {
    fn drop(&mut self) {
        if let Some(chunk) = self.chunk.take() {
            let _ = self.sender.send(chunk);
        }
    }
}

impl FrameUploadPool {
    pub(in crate::canvas_wgpu) fn with_scatter(self, device: &wgpu::Device, enabled: bool) -> Self {
        self.with_scatter_profiled(device, enabled, None)
    }

    /// 原入口借同一实现；只有实际创建的Compute有记录。
    pub(in crate::canvas_wgpu) fn with_scatter_profiled(
        mut self,
        device: &wgpu::Device,
        enabled: bool,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        CreationTiming::factory_branch(timing.as_deref_mut(), "scatter_requested", enabled);
        if enabled {
            self.scatter = ScatterEngine::new(device, timing.as_deref_mut());
        }
        CreationTiming::factory_branch(timing, "scatter_enabled", self.scatter.is_some());
        self
    }
}

impl FrameUploads<'_> {
    /// 在业务提交前调用；原 Copy 的暂存已预留，额外 GPU 预算不足时仍走 Copy。
    pub(in crate::canvas_wgpu) fn prepare_scatter(&mut self, device: &wgpu::Device, required: u64) {
        let Some(engine) = self.pool.scatter.as_ref() else {
            return;
        };
        if required < 65536 || required > engine.storage_limit || self.patch.is_some() {
            return;
        }
        let Some(capacity) = required.checked_next_power_of_two() else {
            return;
        };
        if capacity > engine.storage_limit {
            return;
        }
        if let Some(index) = self
            .pool
            .free_patch
            .iter()
            .enumerate()
            .filter(|(_, p)| p.capacity >= capacity)
            .min_by_key(|(_, p)| p.capacity)
            .map(|(i, _)| i)
        {
            let mut chunk = self.pool.free_patch.swap_remove(index);
            chunk.idle_since = web_time::Instant::now();
            self.patch = Some((chunk, 0));
            return;
        }
        // 不抢占在途版本，也不使原本能完成的 Copy 更新因新优化而失败。
        if self
            .pool
            .reserved
            .load(Ordering::Relaxed)
            .saturating_add(capacity)
            > self.pool.limit
        {
            return;
        }
        self.pool.reserved.fetch_add(capacity, Ordering::Relaxed);
        self.patch = Some((
            PatchChunk {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Xor frame-owned GPU sparse upload patches"),
                    size: capacity,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                capacity,
                reserved: self.pool.reserved.clone(),
                idle_since: web_time::Instant::now(),
            },
            0,
        ));
    }

    pub(in crate::canvas_wgpu) fn scatter_capacity(&self) -> u64 {
        self.patch.as_ref().map_or(0, |(patch, _)| patch.capacity)
    }
}
