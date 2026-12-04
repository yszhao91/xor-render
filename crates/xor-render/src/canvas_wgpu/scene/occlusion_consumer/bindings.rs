//! 命令中的BG、HZB、不可变Uniform与原账本票据共同保活。
use super::super::occlusion::HzbSnapshot;
use super::params::QueryParams;
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use std::sync::Arc;
pub(super) struct QueryUniformOwner {
    pub(super) buffer: wgpu::Buffer,
    pub(super) stride: u64,
    pub(super) lease: ResourceLease,
}
pub(in crate::canvas_wgpu::scene) struct OcclusionQueryBinding {
    pub(in crate::canvas_wgpu::scene) group: wgpu::BindGroup,
    pub(super) source: HzbSnapshot,
    pub(super) uniform: Arc<QueryUniformOwner>,
}
impl OcclusionQueryBinding {
    /// 观察实际immutable slab与同版M1票据，不能单独克隆裸GPU句柄漏收费。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_resources(
        &self,
    ) -> (wgpu::Buffer, [ResourceLease; 4]) {
        (
            self.uniform.buffer.clone(),
            [
                self.uniform.lease.clone(),
                self.source.leases[0].clone(),
                self.source.leases[1].clone(),
                self.source.leases[2].clone(),
            ],
        )
    }
    pub(in crate::canvas_wgpu::scene) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.uniform.lease.clone());
        for lease in &self.source.leases {
            uploads.retain_frame_resource(lease.clone());
        }
    }
    pub(super) fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        source: HzbSnapshot,
        uniform: Arc<QueryUniformOwner>,
        slot: u32,
    ) -> Self {
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("M2实际slot独立source"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&source.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniform.buffer,
                        offset: u64::from(slot) * uniform.stride,
                        size: wgpu::BufferSize::new(96),
                    }),
                },
            ],
        });
        Self {
            group,
            source,
            uniform,
        }
    }
}
pub(super) fn create_uniform(
    device: &wgpu::Device,
    rows: &[QueryParams; 16],
    stride: u64,
    lease: ResourceLease,
) -> Arc<QueryUniformOwner> {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("M2获准不可变96B view slab"),
        size: lease.bytes(),
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: true,
    });
    {
        let mut mapped = buffer.slice(..).get_mapped_range_mut();
        for (slot, row) in rows.iter().enumerate() {
            let start = slot as u64 * stride;
            mapped
                .slice(start as usize..start as usize + 96)
                .copy_from_slice(bytemuck::bytes_of(row));
        }
    }
    buffer.unmap();
    Arc::new(QueryUniformOwner {
        buffer,
        stride,
        lease,
    })
}
