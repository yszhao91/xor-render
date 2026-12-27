//! 表面目录随同版物理页一起替换。只在冷提交映射初值，命令和计数不回读 CPU。
use super::{
    catalog::{Allocation, Directory, Span},
    Kernel, Update,
};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use wgpu::{util::DeviceExt, BufferUsages as Usage};

pub(in crate::canvas_wgpu::scene::surface_outputs) struct Replay {
    pub(super) alloc: Allocation,
    pub(super) spans: Vec<Span>,
    pub(super) lod_start: usize,
    pub(super) span_group: wgpu::BindGroup,
    pub(super) groups: wgpu::Buffer,
    pub(super) scratch: wgpu::Buffer,
    pub(super) commands: wgpu::Buffer,
    pub(super) lease: ResourceLease,
    #[cfg(debug_assertions)]
    pub(super) traced: std::sync::atomic::AtomicBool,
}

impl Update {
    pub(in crate::canvas_wgpu::scene::surface_outputs) fn commit(
        self,
        device: &wgpu::Device,
        kernel: Option<&Kernel>,
        slot: &mut Option<Replay>,
    ) {
        match self {
            Self::Keep => {}
            Self::Drop => *slot = None,
            Self::Install(directory, a, lease) => {
                *slot = Some(Replay::new(device, kernel.unwrap(), *directory, a, lease));
            }
        }
    }
}

impl Replay {
    fn new(
        device: &wgpu::Device,
        k: &Kernel,
        d: Directory,
        a: Allocation,
        lease: ResourceLease,
    ) -> Self {
        #[cfg(debug_assertions)]
        let n = d.groups.len() as u64;
        let init = |name, usage, contents: &[u8]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(name),
                usage,
                contents,
            })
        };
        let uniforms = init(
            "Xor wind bin directory",
            Usage::UNIFORM,
            bytemuck::cast_slice(&d.uniforms),
        );
        let groups = init(
            "Xor wind triangle groups",
            Usage::VERTEX | Usage::STORAGE,
            bytemuck::cast_slice(&d.groups),
        );
        let buffer = |name, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(name),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let common = Usage::STORAGE | Usage::INDIRECT;
        let scratch = buffer(
            "Xor wind group claim and bin count",
            a.scratch,
            common | Usage::COPY_DST | Usage::VERTEX,
        );
        let commands = buffer("Xor compact wind draws", a.commands, common);
        assert_eq!(
            uniforms.size() + groups.size() + scratch.size() + commands.size(),
            lease.bytes()
        );
        let span_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &k.span,
            label: Some("Xor wind bin key"),
            entries: &[wgpu::BindGroupEntry {
                binding: 15,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniforms,
                    offset: 0,
                    size: std::num::NonZeroU64::new(16),
                }),
            }],
        });
        #[cfg(debug_assertions)]
        eprintln!(
            "[WindReplay] bins={} groups={n} bytes={}",
            d.spans.iter().filter(|s| s.capacity > 0).count(),
            lease.bytes()
        );
        Self {
            alloc: a,
            spans: d.spans,
            lod_start: d.lod_start,
            span_group,
            groups,
            scratch,
            commands,
            lease,
            #[cfg(debug_assertions)]
            traced: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub(in crate::canvas_wgpu::scene::surface_outputs) fn bind(
        &self,
        device: &wgpu::Device,
        k: &Kernel,
        ids: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &k.gather.get_bind_group_layout(0),
            label: Some("Xor wind visibility sources"),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(ids),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.groups.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.scratch.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.commands.as_entire_binding(),
                },
            ],
        })
    }
}
