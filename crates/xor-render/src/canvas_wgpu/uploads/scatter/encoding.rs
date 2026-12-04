//! 按验证后的唯一槽位打包；GPU 字写互不重叠，整个有序操作进入取消/重放日志。
use crate::canvas_wgpu::uploads::*;

pub(in crate::canvas_wgpu::uploads) struct ScatterCommand {
    pipeline: wgpu::ComputePipeline,
    bindings: wgpu::BindGroup,
    groups: (u32, u32),
}

impl ScatterCommand {
    pub(in crate::canvas_wgpu::uploads) fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Xor batched sparse field upload"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.dispatch_workgroups(self.groups.0, self.groups.1, 1);
    }
}

impl FrameUploads<'_> {
    /// writes 必须按唯一目标槽位排序并已验证；返回 false 时调用方继续原 Copy。
    pub(in crate::canvas_wgpu) fn write_scattered<T: bytemuck::Pod>(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Buffer,
        base: u64,
        writes: &[(usize, T)],
    ) -> bool {
        let Some(engine) = self.pool.scatter.as_ref() else {
            return false;
        };
        let Some((patch, used)) = self.patch.as_ref() else {
            return false;
        };
        if !target.usage().contains(wgpu::BufferUsages::STORAGE) {
            return false;
        }
        let Some(plan) = super::packet::plan(
            writes,
            base,
            super::packet::PacketLimits {
                used: *used,
                alignment: engine.alignment,
                capacity: patch.capacity,
                storage: engine.storage_limit,
                target_size: target.size(),
                dispatch: engine.dispatch_limit,
            },
        ) else {
            return false;
        };
        let (width, bytes, offset) = (u64::from(plan.width), plan.bytes, plan.offset);
        let mut words = Vec::with_capacity(bytes as usize / 4);
        words.extend_from_slice(&[width as u32, writes.len() as u32, 0, 0]);
        for (slot, value) in writes {
            let address = base / 4 + *slot as u64 * width;
            words.push(address as u32);
            words.extend(
                bytemuck::bytes_of(value)
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|word| u32::from_le_bytes(*word)),
            );
        }
        let source = patch.buffer.clone();
        let pipeline = engine.pipeline.clone();
        let bindings = self.pool.scatter.as_ref().unwrap().layout.clone();
        // 所有字节一次/有限块复制，随后 Scatter，重放不得把两者交换。
        self.write(encoder, &source, offset, bytemuck::cast_slice(&words));
        let group = self
            .pool
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Xor frame sparse upload batch"),
                layout: &bindings,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &source,
                            offset,
                            size: std::num::NonZeroU64::new(bytes),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: target.as_entire_binding(),
                    },
                ],
            });
        let command = ScatterCommand {
            pipeline,
            bindings: group,
            groups: plan.groups,
        };
        command.encode(encoder);
        self.transfers.push(UploadTransfer::Scatter(command));
        self.patch.as_mut().unwrap().1 = offset + bytes;
        self.scatter_dispatches += 1;
        self.scatter_written_bytes += plan.written_bytes;
        true
    }
}
