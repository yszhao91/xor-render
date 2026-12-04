//! 准入之后才创建目录和独立GPU输出；初始化不是可重放的帧Copy。
use super::catalog::SeedCatalogPlan;
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use wgpu::util::DeviceExt;

pub(super) struct SeedResources {
    pub(super) plan: SeedCatalogPlan,
    pub(super) buffers: [wgpu::Buffer; 6],
    pub(super) draw: wgpu::BindGroup,
    // 缓存中所有真实GPU owner先Drop，最后凭证才退款；票据不持GPU句柄。
    pub(super) leases: [ResourceLease; 6],
}

impl SeedResources {
    pub(super) fn new(
        device: &wgpu::Device,
        plan: SeedCatalogPlan,
        leases: [ResourceLease; 6],
        draw_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        assert!(!plan.candidates.is_empty());
        let candidates = initialized(
            device,
            "HZB seed真实绘制引用",
            bytemuck::cast_slice(&plan.candidates),
            wgpu::BufferUsages::STORAGE,
        );
        let bins = initialized(
            device,
            "HZB seed真实几何目录",
            bytemuck::cast_slice(&plan.bins),
            wgpu::BufferUsages::STORAGE,
        );
        let selected = output(
            device,
            "HZB GPU选出绘制引用",
            plan.bytes[2],
            wgpu::BufferUsages::STORAGE,
        );
        let args = output(
            device,
            "HZB GPU indexed-indirect参数",
            plan.bytes[3],
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
        );
        let mut bases = vec![0u8; plan.bytes[4] as usize];
        for (i, bin) in plan.bins.iter().enumerate() {
            let start = i * plan.stride as usize;
            bases[start..start + 16].copy_from_slice(bytemuck::bytes_of(&[
                bin.output_first,
                0u32,
                0,
                0,
            ]));
        }
        let bases = initialized(
            device,
            "HZB seed每bin动态base",
            &bases,
            wgpu::BufferUsages::UNIFORM,
        );
        let counts = [plan.candidates.len() as u32, plan.bins.len() as u32, 0, 0];
        let counts = initialized(
            device,
            "HZB seed不可变计数",
            bytemuck::bytes_of(&counts),
            wgpu::BufferUsages::UNIFORM,
        );
        let draw = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HZB seed实际GPU选出引用"),
            layout: draw_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: selected.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &bases,
                        offset: 0,
                        size: wgpu::BufferSize::new(16),
                    }),
                },
            ],
        });
        Self {
            plan,
            buffers: [candidates, bins, selected, args, bases, counts],
            leases,
            draw,
        }
    }

    pub(super) fn retain(&self, uploads: &mut FrameUploads<'_>, indices: &[usize]) {
        // 这些资源本帧由CS/栅格实际消费；没有BufferCopy，不能继承到NoRender的Copy重放。
        for &index in indices {
            uploads.retain_frame_resource(self.leases[index].clone());
        }
    }
}

pub(super) fn initialized(
    device: &wgpu::Device,
    label: &str,
    bytes: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytes,
        usage: usage
            | if cfg!(test) {
                wgpu::BufferUsages::COPY_SRC
            } else {
                wgpu::BufferUsages::empty()
            },
    })
}

fn output(
    device: &wgpu::Device,
    label: &str,
    bytes: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes,
        usage: usage
            | if cfg!(test) {
                wgpu::BufferUsages::COPY_SRC
            } else {
                wgpu::BufferUsages::empty()
            },
        mapped_at_creation: false,
    })
}
