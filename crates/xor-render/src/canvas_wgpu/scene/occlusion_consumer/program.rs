//! Flat/HISM/LOD 与可选分簇深度命令读取同帧 HZB。旧扫描与阴影不绑 HZB。
use super::super::visibility;
pub(in crate::canvas_wgpu::scene) struct OcclusionQueryPrograms {
    pub(in crate::canvas_wgpu::scene) layout: wgpu::BindGroupLayout,
    pub(in crate::canvas_wgpu::scene) cluster_args: wgpu::ComputePipeline,
    pub(in crate::canvas_wgpu::scene) spatial_args: Option<wgpu::ComputePipeline>,
    pub(in crate::canvas_wgpu::scene) flat: wgpu::ComputePipeline,
    pub(in crate::canvas_wgpu::scene) spatial: Option<wgpu::ComputePipeline>,
    pub(in crate::canvas_wgpu::scene) lod: Option<wgpu::ComputePipeline>,
}
impl OcclusionQueryPrograms {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        2 + u32::from(self.spatial_args.is_some())
            + u32::from(self.spatial.is_some())
            + u32::from(self.lod.is_some())
    }
    pub(in crate::canvas_wgpu::scene) fn required_count(device: &wgpu::Device) -> u32 {
        2 + 2 * u32::from(Self::spatial_supported(device))
            + u32::from(visibility::lod::LodCapabilities::new(device).supported())
    }
    fn spatial_supported(device: &wgpu::Device) -> bool {
        let limits = device.limits();
        limits.max_storage_buffers_per_shader_stage >= 8 && limits.max_bindings_per_bind_group >= 10
    }
    pub(in crate::canvas_wgpu::scene) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("M2同帧HZB读者"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(96),
                    },
                    count: None,
                },
            ],
        });
        let create = |source: String, base: wgpu::BindGroupLayout, entry: &str| {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("M2实际候选筛选"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("M2保持原Storage布局"),
                bind_group_layouts: &[Some(&base), Some(&layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: if entry == "write_arguments" {
                        &[("GLOBAL_FIRST_INSTANCE", 1.0)]
                    } else {
                        &[]
                    },
                    ..Default::default()
                },
                cache: None,
            })
        };
        let flat = create(
            visibility::shader_source::source_with_occlusion(false, true),
            visibility::compute::binding_layout(device, false),
            "cull_scan",
        );
        let spatial_supported = Self::spatial_supported(device);
        let spatial = spatial_supported.then(|| {
            create(
                visibility::shader_source::source_with_occlusion(true, true),
                visibility::compute::binding_layout(device, true),
                "traverse_hierarchy",
            )
        });
        let lod = visibility::lod::LodCapabilities::new(device)
            .supported()
            .then(|| {
                create(
                    visibility::lod::shader_source::count_with_occlusion(true),
                    visibility::lod::pipelines::layout(device, false),
                    "cull_scan",
                )
            });
        let depth = |spatial| {
            create(
                visibility::shader_source::source_with_occlusion(spatial, true),
                visibility::compute::binding_layout(device, spatial),
                "write_arguments",
            )
        };
        let cluster_args = depth(false);
        let spatial_args = spatial_supported.then(|| depth(true));
        Self {
            cluster_args,
            spatial_args,
            layout,
            flat,
            spatial,
            lod,
        }
    }
}
