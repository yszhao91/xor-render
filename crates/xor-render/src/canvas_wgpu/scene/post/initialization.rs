//! 固定后处理管线和有界逐视图Uniform slab；不会逐帧创建管线。
use super::super::{
    post_pipeline,
    targets::{HDR_FORMAT, PERCEPTUAL_FORMAT},
};
use super::{PostProcessor, params, shader};
use crate::canvas_wgpu::initialization::timing::CreationTiming;

impl PostProcessor {
    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
        output_format: wgpu::TextureFormat,
        output_sample_count: u32,
        mode: crate::production::SpatialAaMode,
        debug_view: crate::production::DebugViewMode,
        uniform_lease: crate::canvas_wgpu::resource_budget::ResourceLease,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        let layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "post",
            "post",
            "layout_factory",
            "bindings",
            || post_pipeline::create_layout(device),
        );
        let pipeline_layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "post",
            "post",
            "layout_factory",
            "pipeline_layout",
            || {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Xor production post layout"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                })
            },
        );
        let source = CreationTiming::factory(
            timing.as_deref_mut(),
            "post",
            "post",
            "cpu_source",
            "source",
            shader::source,
        );
        let shader = CreationTiming::factory(
            timing.as_deref_mut(),
            "post",
            "post",
            "shader_module_api",
            "module",
            || {
                device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Xor production post shader"),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                })
            },
        );
        let uniform_stride =
            params::uniform_stride(device.limits().min_uniform_buffer_offset_alignment);
        let aa_enabled = mode == crate::production::SpatialAaMode::Fxaa;
        CreationTiming::factory_branch(timing.as_deref_mut(), "post_fxaa", aa_enabled);
        let capacity = Self::uniform_capacity(&device.limits()).expect("Post实际slab已前置预检");
        assert_eq!(
            uniform_lease.bytes(),
            capacity,
            "实际Uniform与原容量票据一一配对"
        );
        let uniform = CreationTiming::factory(
            timing.as_deref_mut(),
            "post",
            "post_resources",
            "resource_factory",
            "uniform",
            || {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Xor production post view uniform slab"),
                    size: capacity,
                    usage: wgpu::BufferUsages::UNIFORM
                        | wgpu::BufferUsages::COPY_DST
                        | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                })
            },
        );
        let sampler = CreationTiming::factory(
            timing.as_deref_mut(),
            "post",
            "post_resources",
            "resource_factory",
            "sampler",
            || {
                device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("Xor production post sampler"),
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    ..Default::default()
                })
            },
        );
        let pipeline = |entry: &'static str,
                        format,
                        samples,
                        timing: Option<&mut CreationTiming>| {
            CreationTiming::factory(timing, "post", "post", "raster_factory", entry, || {
                post_pipeline::pipeline(device, &shader, &pipeline_layout, entry, format, samples)
            })
        };
        Self {
            extract: pipeline("fs_extract", HDR_FORMAT, 1, timing.as_deref_mut()),
            horizontal: pipeline("fs_blur_horizontal", HDR_FORMAT, 1, timing.as_deref_mut()),
            vertical: pipeline("fs_blur_vertical", HDR_FORMAT, 1, timing.as_deref_mut()),
            tonemap: pipeline(
                "fs_tonemap",
                output_format,
                output_sample_count,
                timing.as_deref_mut(),
            ),
            tonemap_perceptual: aa_enabled.then(|| {
                pipeline(
                    "fs_tonemap_perceptual",
                    PERCEPTUAL_FORMAT,
                    1,
                    timing.as_deref_mut(),
                )
            }),
            spatial_aa: aa_enabled
                .then(|| pipeline("fs_spatial_aa", output_format, output_sample_count, timing)),
            debug_view,
            layout,
            sampler,
            uniform,
            uniform_stride,
            uniform_lease,
        }
    }
}
