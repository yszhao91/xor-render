//! 四个真实Compute管线共享3个绑定，按原可选程序预算冷准入。
pub(in crate::canvas_wgpu::scene) struct DirectoryProgram {
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) count: wgpu::ComputePipeline,
    pub(super) scan: wgpu::ComputePipeline,
    pub(super) carry: wgpu::ComputePipeline,
    pub(super) scatter: wgpu::ComputePipeline,
}

impl DirectoryProgram {
    pub fn new(device: &wgpu::Device) -> Self {
        let entries = [
            (
                0,
                wgpu::BufferBindingType::Storage { read_only: false },
                false,
                4,
            ),
            (
                1,
                wgpu::BufferBindingType::Storage { read_only: false },
                false,
                4,
            ),
            (
                2,
                wgpu::BufferBindingType::Uniform,
                true,
                super::PARAM_BYTES,
            ),
        ]
        .map(|(binding, ty, dynamic, size)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: dynamic,
                min_binding_size: std::num::NonZeroU64::new(size),
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor bounded light directory compute layout"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor bounded light directory pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor Count Scan Carry Scatter source-order light words"),
            source: wgpu::ShaderSource::Wgsl(source().into()),
        });
        let create = |entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            count: create("count_words"),
            scan: create("scan_words"),
            carry: create("carry_words"),
            scatter: create("scatter_words"),
            layout,
        }
    }
}

pub(super) fn source() -> String {
    [
        include_str!("layout.wgsl"),
        include_str!("count_scatter.wgsl"),
        include_str!("scan.wgsl"),
    ]
    .join("\n")
}
