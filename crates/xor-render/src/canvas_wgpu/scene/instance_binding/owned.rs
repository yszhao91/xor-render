//! 场景绑定的资源owner；GPU句柄的每次克隆必须同步保留同一分配凭证。
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene) struct SceneBindGroup {
    gpu: wgpu::BindGroup,
    uniforms: super::super::view_uniforms::ViewUniforms,
    leases: Vec<ResourceLease>,
    buffers: Vec<(u32, wgpu::Buffer, u64, Option<std::num::NonZeroU64>)>,
}

impl SceneBindGroup {
    pub(super) fn new(
        gpu: wgpu::BindGroup,
        uniforms: super::super::view_uniforms::ViewUniforms,
        leases: Vec<ResourceLease>,
        buffers: Vec<(u32, wgpu::Buffer, u64, Option<std::num::NonZeroU64>)>,
    ) -> Self {
        Self {
            gpu,
            uniforms,
            leases,
            buffers,
        }
    }

    /// 同实际原0..6资源装配Wind7；static offset不增加旧dynamic数量。
    pub(in crate::canvas_wgpu::scene) fn with_wind(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        bank: &super::super::wind::ownership::WindBank,
        recipe: usize,
    ) -> Self {
        let mut entries = self
            .buffers
            .iter()
            .map(|(binding, buffer, offset, size)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer,
                    offset: *offset,
                    size: *size,
                }),
            })
            .collect::<Vec<_>>();
        entries.push(wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &bank.buffer,
                offset: recipe as u64 * bank.stride,
                size: std::num::NonZeroU64::new(64),
            }),
        });
        let gpu = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor same-owner wind scene binding"),
            layout,
            entries: &entries,
        });
        let mut leases = self.leases.clone();
        leases.push(bank.lease.clone());
        Self {
            gpu,
            uniforms: self.uniforms.clone(),
            leases,
            buffers: self.buffers.clone(),
        }
    }
    pub(in crate::canvas_wgpu::scene) fn gpu(&self) -> &wgpu::BindGroup {
        &self.gpu
    }

    /// 本帧纯读取绑定，不作为可重放上传依赖长期保留旧表。
    pub(in crate::canvas_wgpu::scene) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        self.uniforms.retain_read(uploads);
        for lease in &self.leases {
            uploads.retain_frame_resource(lease.clone());
        }
    }
}

impl PartialEq for SceneBindGroup {
    fn eq(&self, other: &Self) -> bool {
        self.gpu == other.gpu
            && self.uniforms.same_resources(&other.uniforms)
            && self.leases.len() == other.leases.len()
            && self
                .leases
                .iter()
                .zip(&other.leases)
                .all(|(a, b)| a.same_allocation(b))
    }
}

// 既有私有图像probe只借GPU绑定；持久owner与Clone仍必须保留完整wrapper。
impl std::ops::Deref for SceneBindGroup {
    type Target = wgpu::BindGroup;
    fn deref(&self) -> &Self::Target {
        self.gpu()
    }
}
