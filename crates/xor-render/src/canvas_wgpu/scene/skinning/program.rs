//! 单个真实Compute程序；候选通过原联合ProgramBudget后才发布。
use std::{num::NonZeroU64, sync::Arc};
pub(in crate::canvas_wgpu::scene) struct SkinningProgram {
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) pipeline: wgpu::ComputePipeline,
}
impl SkinningProgram {
    pub(in crate::canvas_wgpu::scene) fn new(device: &wgpu::Device) -> Arc<Self> {
        let entries = std::array::from_fn::<_, 7, _>(|i| wgpu::BindGroupLayoutEntry {
            binding: i as u32,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: if i == 5 {
                    wgpu::BufferBindingType::Uniform
                } else {
                    wgpu::BufferBindingType::Storage {
                        read_only: i < 3 || i == 6,
                    }
                },
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(if i == 1 || i == 2 {
                    64
                } else if i == 4 || i == 5 {
                    16
                } else {
                    4
                }),
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor skin actual eight influences"),
            entries: &entries,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor actual skin compute 72/64 ABI"),
            source: wgpu::ShaderSource::Wgsl(include_str!("compute.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor skin compute layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Xor skin eight influences compute"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        Arc::new(Self { layout, pipeline })
    }
}

impl SkinningProgram {
    pub(super) fn dispatch(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        buffers: [&wgpu::Buffer; 7],
        groups: [u32; 2],
    ) {
        let entries = std::array::from_fn::<_, 7, _>(|i| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: buffers[i].as_entire_binding(),
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor skin actual page/actor"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Xor skin actual dispatch"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups[0], groups[1], 1);
    }
}
