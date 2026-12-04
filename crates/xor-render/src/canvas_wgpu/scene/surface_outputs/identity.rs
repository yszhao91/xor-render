//! 不透明来源身份Buffer独立于GPU对象槽；与绑定及编码读者持有同一票据。
mod plan;
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use crate::production::{AuxiliaryGraphBuffer, AuxiliaryGraphBufferUsage};
pub(super) use plan::SourceIdentityPlan;
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct SourceIdentityBuffer {
    buffer: wgpu::Buffer,
    binding: wgpu::BindGroup,
    lease: ResourceLease,
    tokens: Arc<[u32]>,
    lookup: Arc<[String]>,
    storage: bool,
}
impl SourceIdentityBuffer {
    pub(in crate::canvas_wgpu) fn logical_bytes(&self) -> u64 {
        self.buffer.size()
    }
    /// 同预算域的不可复用目录版本；与lookup一起发布，不是持久对象ID。
    pub(in crate::canvas_wgpu) fn generation(&self) -> u64 {
        self.lease.id()
    }
    /// index0保留空字符串，非零token直接索引真实作者对象id。
    pub(in crate::canvas_wgpu) fn lookup(&self) -> &Arc<[String]> {
        &self.lookup
    }
    pub(in crate::canvas_wgpu) fn output_lease(&self) -> &ResourceLease {
        &self.lease
    }
    /// 只借真实Buffer与同一票据；motion联合BG不另造身份目录。
    pub(super) fn storage_input(&self) -> Option<(&wgpu::Buffer, &ResourceLease)> {
        self.storage.then_some((&self.buffer, &self.lease))
    }
    pub(super) fn graph_buffer(&self) -> AuxiliaryGraphBuffer {
        AuxiliaryGraphBuffer {
            allocation_id: self.lease.id(),
            logical_bytes: self.buffer.size(),
            usage: if self.storage {
                AuxiliaryGraphBufferUsage::Storage
            } else {
                AuxiliaryGraphBufferUsage::Vertex
            },
        }
    }
    pub(super) fn bind(&self, pass: &mut wgpu::RenderPass<'_>, uploads: &mut FrameUploads<'_>) {
        self.bind_slot(pass, uploads, 2);
    }
    pub(super) fn bind_slot(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
        slot: u32,
    ) {
        uploads.retain_frame_resource(self.lease.clone());
        if self.storage {
            pass.set_bind_group(2, &self.binding, &[]);
        } else {
            pass.set_vertex_buffer(slot, self.buffer.slice(..));
        }
    }
}

impl SourceIdentityPlan {
    /// 消费联合计划已收费的票据；这里没有reserve或可失败业务分支。
    pub(super) fn create(
        self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        lease: ResourceLease,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> SourceIdentityBuffer {
        assert_eq!(lease.bytes(), self.bytes);
        let usage = if self.storage {
            wgpu::BufferUsages::STORAGE
        } else {
            wgpu::BufferUsages::VERTEX
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor screen surface stable source tokens"),
            size: self.bytes,
            usage: usage
                | wgpu::BufferUsages::COPY_DST
                | if cfg!(test) {
                    wgpu::BufferUsages::COPY_SRC
                } else {
                    wgpu::BufferUsages::empty()
                },
            mapped_at_creation: false,
        });
        let entries = if self.storage {
            vec![wgpu::BindGroupEntry {
                binding: 9,
                resource: buffer.as_entire_binding(),
            }]
        } else {
            Vec::new()
        };
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor owned stable source identity binding"),
            layout,
            entries: &entries,
        });
        uploads.retain_resource(lease.clone());
        let empty = [0_u32];
        let tokens = if self.tokens.is_empty() {
            &empty[..]
        } else {
            &self.tokens[..]
        };
        uploads.write(encoder, &buffer, 0, bytemuck::cast_slice(tokens));
        SourceIdentityBuffer {
            buffer,
            binding,
            lease,
            tokens: self.tokens.into(),
            lookup: self.lookup,
            storage: self.storage,
        }
    }
}
