//! 同一闭合Context的不可变Count程序；目录COW不重复组装Shader或创建PSO。
use std::sync::Arc;
use xor_gpu::GpuContext;

pub(in crate::canvas_wgpu::scene) struct DrawCountProgram {
    // 私有工厂保留同一实际Context；不能独立更换Device或用局部Eq伪造来源。
    pub(super) context: Arc<GpuContext>,
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) classify: wgpu::ComputePipeline,
    pub(super) scan: wgpu::ComputePipeline,
    pub(super) scatter: wgpu::ComputePipeline,
    pub(super) dispatch_limit: u32,
}

impl DrawCountProgram {
    pub(super) fn new(context: Arc<GpuContext>) -> Self {
        let device = context.device();
        // 私有生产调用已经通过closed Context准入；此断言不能冒充公共能力查询。
        assert!(device.features().contains(
            wgpu::Features::MULTI_DRAW_INDIRECT_COUNT | wgpu::Features::INDIRECT_FIRST_INSTANCE
        ));
        assert_eq!(device.adapter_info().backend, wgpu::Backend::Vulkan);
        let mut entries = Vec::with_capacity(8);
        for binding in 0..6 {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage {
                        read_only: binding < 3,
                    },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            });
        }
        for (binding, size) in [(6, 112), (7, 16)] {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(size),
                },
                count: None,
            });
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor actual GPU draw-count compute bindings"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor GPU draw-count pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor stable GPU active draw-count shader"),
            source: wgpu::ShaderSource::Wgsl(source().into()),
        });
        let pipeline = |entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let classify = pipeline("classify_scan");
        let scan = pipeline("scan_levels");
        let scatter = pipeline("scatter_arguments");
        let dispatch_limit = device.limits().max_compute_workgroups_per_dimension;
        Self {
            context,
            layout,
            classify,
            scan,
            scatter,
            dispatch_limit,
        }
    }

    /// 资源/BG只能由创建程序的真实设备分配，不接受裸Device配对参数。
    pub(super) fn device(&self) -> &wgpu::Device {
        self.context.device()
    }
}

pub(super) fn source() -> String {
    [
        include_str!("../shaders/draw_count_scan.wgsl"),
        include_str!("../shaders/draw_count_scatter.wgsl"),
    ]
    .join("\n")
}
