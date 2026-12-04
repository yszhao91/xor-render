//! 两个 Storage 绑定的普通 Compute，不依赖原子、可选 first-instance 或全局忙等。
use crate::canvas_wgpu::initialization::timing::CreationTiming;
pub(in crate::canvas_wgpu::uploads) struct ScatterEngine {
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) pipeline: wgpu::ComputePipeline,
    pub(super) alignment: u64,
    pub(super) storage_limit: u64,
    pub(super) dispatch_limit: u32,
}

impl ScatterEngine {
    pub(super) fn new(
        device: &wgpu::Device,
        mut timing: Option<&mut CreationTiming>,
    ) -> Option<Self> {
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage < 2
            || limits.max_compute_workgroups_per_dimension == 0
            || limits.max_compute_invocations_per_workgroup < 64
            || limits.max_compute_workgroup_size_x < 64
            || limits.max_bindings_per_bind_group < 2
        {
            return None;
        }
        let layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "canvas_state_and_uploads",
            "scatter",
            "layout_factory",
            "bindings",
            || {
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("Xor sparse upload scatter bindings"),
                    entries: &[0, 1].map(|binding| wgpu::BindGroupLayoutEntry {
                        binding,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage {
                                read_only: binding == 0,
                            },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    }),
                })
            },
        );
        let source = CreationTiming::factory(
            timing.as_deref_mut(),
            "canvas_state_and_uploads",
            "scatter",
            "cpu_source",
            "source",
            || include_str!("write_updates.wgsl"),
        );
        let shader = CreationTiming::factory(
            timing.as_deref_mut(),
            "canvas_state_and_uploads",
            "scatter",
            "shader_module_api",
            "module",
            || {
                device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Xor sparse upload scatter shader"),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                })
            },
        );
        let pipeline_layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "canvas_state_and_uploads",
            "scatter",
            "layout_factory",
            "pipeline_layout",
            || {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Xor sparse upload layout"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                })
            },
        );
        let pipeline = CreationTiming::factory(
            timing,
            "canvas_state_and_uploads",
            "scatter",
            "compute_factory",
            "scatter_updates",
            || {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("Xor sparse upload scatter"),
                    layout: Some(&pipeline_layout),
                    module: &shader,
                    entry_point: Some("scatter_updates"),
                    compilation_options: Default::default(),
                    cache: None,
                })
            },
        );
        Some(Self {
            layout,
            pipeline,
            alignment: u64::from(limits.min_storage_buffer_offset_alignment).max(4),
            storage_limit: limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size),
            dispatch_limit: limits.max_compute_workgroups_per_dimension,
        })
    }
}
