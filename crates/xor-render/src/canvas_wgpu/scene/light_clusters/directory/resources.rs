//! scratch与静态slab各自独立收费；BindGroup不能脱离同版票据寿命。
use super::{DirectoryLayout, DirectoryParams, DirectoryProgram};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};

pub(in crate::canvas_wgpu::scene) struct DirectoryResources {
    pub(in crate::canvas_wgpu::scene) scratch: wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) uniform: wgpu::Buffer,
    pub(super) binding: wgpu::BindGroup,
    pub(in crate::canvas_wgpu::scene) leases: [ResourceLease; 2],
}
impl DirectoryResources {
    pub fn create(
        device: &wgpu::Device,
        program: &DirectoryProgram,
        layout: DirectoryLayout,
        words: u32,
        mask: &wgpu::Buffer,
        leases: [ResourceLease; 2],
    ) -> Self {
        assert_eq!(leases[0].bytes(), layout.scratch_bytes);
        assert_eq!(leases[1].bytes(), layout.uniform_bytes);
        let scratch = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor local light directory count prefix scratch"),
            size: layout.scratch_bytes,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor immutable light directory dynamic scan layout slab"),
            size: layout.uniform_bytes,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        {
            let mut mapped = uniform.slice(..).get_mapped_range_mut();
            // 只写实际64B参数；动态对齐padding不进入任何Shader绑定范围。
            let mut write = |row: usize, value: DirectoryParams| {
                let start = row * layout.uniform_stride as usize;
                mapped
                    .slice(start..start + super::PARAM_BYTES as usize)
                    .copy_from_slice(value.bytes());
            };
            write(
                0,
                DirectoryParams::new(layout, words, layout.levels[0], 0, layout.dispatch[0]),
            );
            for index in 0..layout.level_count {
                let level = layout.levels[index];
                write(
                    1 + index,
                    DirectoryParams::new(layout, words, level, 0, level.dispatch[0]),
                );
            }
            for index in (0..layout.level_count - 1).rev() {
                let level = layout.levels[index];
                let row = layout.level_count + (layout.level_count - 1 - index);
                write(
                    row,
                    DirectoryParams::new(
                        layout,
                        words,
                        level,
                        layout.levels[index + 1].prefix,
                        level.dispatch[0],
                    ),
                );
            }
        }
        uniform.unmap();
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor local light directory paired compute resources"),
            layout: &program.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: scratch.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: mask.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniform,
                        offset: 0,
                        size: std::num::NonZeroU64::new(super::PARAM_BYTES),
                    }),
                },
            ],
        });
        Self {
            scratch,
            uniform,
            binding,
            leases,
        }
    }
    pub fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        for lease in &self.leases {
            uploads.retain_frame_resource(lease.clone());
        }
    }
    pub fn resident_bytes(&self) -> u64 {
        self.scratch.size() + self.uniform.size()
    }
}
