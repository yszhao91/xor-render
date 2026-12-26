//! 上传字节在对应编码器中复制；每个暂存块只能在完成映射回调后再分配。

use super::*;
use crate::canvas_wgpu::CanvasRenderError;

impl FrameUploads<'_> {
    /// 只允许显式诊断用同设备查询集，防止拿到其他上下文的命令编码器。
    #[cfg(debug_assertions)]
    pub(in crate::canvas_wgpu) fn statistics_device(&self) -> &wgpu::Device {
        &self.pool.device
    }
    pub(in crate::canvas_wgpu) fn retain_environment_cook_program(
        &mut self,
        p: Arc<crate::canvas_wgpu::scene::CookPipelines>,
    ) {
        if !self
            .environment_programs
            .iter()
            .any(|old| Arc::ptr_eq(old, &p))
        {
            self.environment_programs.push(p);
        }
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn test_retained_resource_count(&self) -> usize {
        self.leases.len()
    }
    /// 恢复可能因资源预算失败；只有恢复成功才能清除持久重建标记。
    pub(in crate::canvas_wgpu) fn acknowledge_scene_rebuild(&mut self) {
        self.pool.rebuild_required = false;
        self.scene_rebuild_required = false;
    }
    /// 后续子系统的上传余量参与每次完整预留，避免先提交对象再发现灯表预算不足。
    /// 只改变容量合同，不计入实际上传；调用方在尾部写入前显式清除。
    pub(in crate::canvas_wgpu) fn set_tail_reserve(&mut self, bytes: u64) {
        self.tail_reserve = bytes;
    }

    /// 业务计划提交前预留含对齐开销的总空间，之后 write 不再有预算失败。
    pub(in crate::canvas_wgpu) fn prepare(
        &mut self,
        device: &wgpu::Device,
        required: u64,
    ) -> Result<(), CanvasRenderError> {
        let required = super::reservation::required_with_tail(
            required,
            self.tail_reserve,
            self.reserved(),
            self.pool.limit,
        )?;
        let mut capacity = self.capacity();
        if capacity >= required {
            return Ok(());
        }
        let mut idle = self
            .pool
            .free
            .iter()
            .map(|chunk| chunk.capacity)
            .collect::<Vec<_>>();
        let current = if self.bytes == 0 {
            idle.extend(self.chunks.iter().map(|(chunk, _)| chunk.capacity));
            0
        } else {
            capacity
        };
        let idle_patch = self
            .pool
            .free_patch
            .iter()
            .map(|chunk| chunk.capacity)
            .collect::<Vec<_>>();
        super::reservation::Reservation {
            required,
            current,
            idle: &idle,
            idle_patch: &idle_patch,
            reserved: self.reserved(),
            limit: self.pool.limit,
            max_chunk: self.pool.max_chunk,
        }
        .check()?;
        if self.bytes == 0 {
            let idle_since = web_time::Instant::now();
            self.pool
                .free
                .extend(self.chunks.drain(..).map(|(mut chunk, _)| {
                    chunk.idle_since = idle_since;
                    chunk
                }));
            capacity = 0;
        }
        while capacity < required {
            let size = (required - capacity)
                .max(65536)
                .checked_next_power_of_two()
                .unwrap_or(u64::MAX)
                .min(self.pool.max_chunk);
            let chunk = self.pool.allocate(device, size)?;
            capacity += chunk.capacity;
            self.chunks.push((chunk, 0));
        }
        Ok(())
    }

    pub(in crate::canvas_wgpu) fn write(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Buffer,
        mut offset: u64,
        mut data: &[u8],
    ) {
        assert!(offset.is_multiple_of(4) && data.len().is_multiple_of(4));
        for (chunk, used) in &mut self.chunks {
            if data.is_empty() {
                break;
            }
            let aligned = used.div_ceil(8) * 8;
            // maxBufferSize只保证4B合法，满块容量可非8B倍数；不能先对齐再无符号减法。
            if aligned > chunk.capacity {
                continue;
            }
            *used = aligned;
            let len = data.len().min((chunk.capacity - *used) as usize);
            if len == 0 {
                continue;
            }
            {
                let mut mapped = chunk.buffer.slice(..).get_mapped_range_mut();
                mapped
                    .slice(*used as usize..*used as usize + len)
                    .copy_from_slice(&data[..len]);
            }
            encoder.copy_buffer_to_buffer(&chunk.buffer, *used, target, offset, len as u64);
            self.transfers.push(UploadTransfer::Copy(BufferCopy {
                named_parameters: false,
                target_lease: None,
                source: chunk.buffer.clone(),
                source_offset: *used,
                target: target.clone(),
                target_offset: offset,
                size: len as u64,
                receipt: None,
            }));
            *used += len as u64;
            offset += len as u64;
            self.bytes += len as u64;
            self.copy_commands += 1;
            data = &data[len..];
        }
        assert!(data.is_empty(), "提交前必须预留全部上传字节和对齐空间");
    }

    pub(in crate::canvas_wgpu) fn capacity(&self) -> u64 {
        self.chunks.iter().map(|(chunk, _)| chunk.capacity).sum()
    }
    pub(in crate::canvas_wgpu) fn reserved(&self) -> u64 {
        self.pool.reserved.load(Ordering::Relaxed)
    }

    /// 纹理计划必须使用实际上传池块上限，避免一行跨越无法拼接的 GPU copy 源。
    pub(in crate::canvas_wgpu) fn max_chunk_bytes(&self) -> u64 {
        self.pool.max_chunk
    }
    pub(in crate::canvas_wgpu) fn budget_bytes(&self) -> u64 {
        self.pool.limit
    }

    /// 只携同本帧实际资源；不得遍历历史账本再次延长全部旧版本寿命。
    pub(in crate::canvas_wgpu) fn retain_resource(&mut self, lease: ResourceLease) {
        self.leases.retain_copy(lease);
    }

    /// 只有真正draw使用的作者PSO读者；不加入Copy日志或重放来源。
    pub(in crate::canvas_wgpu) fn retain_author_program(
        &mut self,
        owner: Arc<crate::canvas_wgpu::scene::material_programs::AuthorProgramOwner>,
    ) {
        self.retain_author_owner(RetainedAuthorProgram::Surface(owner));
    }
    pub(in crate::canvas_wgpu) fn retain_graphics_program(
        &mut self,
        program: crate::canvas_wgpu::compute::PreparedGraphicsProgram,
    ) {
        self.retain_author_owner(RetainedAuthorProgram::Graphics(program));
    }
    fn retain_author_owner(&mut self, owner: RetainedAuthorProgram) {
        if !self.author_programs.iter().any(|p| p.same(&owner)) {
            self.author_programs.push(owner);
        }
    }

    /// 当前附件读者不属于上传复制依赖；旧帧重放不应延长无关附件寿命。
    pub(in crate::canvas_wgpu) fn retain_frame_resource(&mut self, lease: ResourceLease) {
        self.leases.retain_read(lease);
    }
}
