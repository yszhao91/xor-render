//! 背景深度解析、逐mip面积过滤和共享深度透射覆盖按需准备；提交后不临场编译。
use super::super::SceneRenderer;
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct GlassBackgroundProgram {
    pub(in crate::canvas_wgpu::scene) reuse: Option<super::depth_reuse::DepthReuse>,
    pub(super) depth_layout: wgpu::BindGroupLayout,
    pub(super) pyramid_layout: wgpu::BindGroupLayout,
    pub(super) depth: wgpu::RenderPipeline,
    pub(super) pyramid: wgpu::RenderPipeline,
    pub(super) sampler: wgpu::Sampler,
}
pub(in crate::canvas_wgpu::scene) struct GlassBackgroundStage {
    samples: u32,
    reuse: bool,
}
impl GlassBackgroundStage {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        2 + u32::from(self.reuse)
    }
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
    ) -> Arc<GlassBackgroundProgram> {
        let texture = |sample, ms| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: sample,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: ms,
            },
            count: None,
        };
        let uniform = wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(32),
            },
            count: None,
        };
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor immutable opaque depth layout"),
            entries: &[
                texture(wgpu::TextureSampleType::Depth, self.samples == 4),
                uniform,
            ],
        });
        let pyramid_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor area rough pyramid layout"),
            entries: &[texture(
                wgpu::TextureSampleType::Float { filterable: false },
                false,
            )],
        });
        let vertex = include_str!("shaders/fullscreen.wgsl");
        let depth = include_str!("shaders/depth.wgsl")
            .replace(
                "DEPTH_TYPE",
                if self.samples == 4 {
                    "texture_depth_multisampled_2d"
                } else {
                    "texture_depth_2d"
                },
            )
            .replace(
                "DEPTH_LOAD",
                if self.samples == 4 {
                    "var d=0.0; for(var i=0;i<4;i++){d=max(d,textureLoad(source,p,i));} return d;"
                } else {
                    "return textureLoad(source,p,0);"
                },
            );
        let create = |layout: &wgpu::BindGroupLayout, source: String, format, label| {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_full"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let depth = create(
            &depth_layout,
            format!("{vertex}\n{depth}"),
            wgpu::TextureFormat::R32Float,
            "Xor reverse nearest opaque depth",
        );
        let pyramid = create(
            &pyramid_layout,
            format!("{vertex}\n{}", include_str!("shaders/pyramid.wgsl")),
            wgpu::TextureFormat::Rgba16Float,
            "Xor NPOT area rough pyramid",
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Xor clipped glass sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Arc::new(GlassBackgroundProgram {
            reuse: self
                .reuse
                .then(|| super::depth_reuse::DepthReuse::create(device, self.samples)),
            depth_layout,
            pyramid_layout,
            depth,
            pyramid,
            sampler,
        })
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn stage_glass_background(
        &self,
        device: &wgpu::Device,
        required: bool,
    ) -> Result<Option<GlassBackgroundStage>, CanvasRenderError> {
        if !required || self.glass.program.is_some() {
            return Ok(None);
        }
        let l = device.limits();
        if l.max_sampled_textures_per_shader_stage < 1
            || l.max_uniform_buffers_per_shader_stage < 1
            || l.max_dynamic_uniform_buffers_per_pipeline_layout < 1
        {
            return Err(super::budget::invalid("玻璃背景程序超出实际Device"));
        }
        Ok(Some(GlassBackgroundStage {
            samples: self.pipelines.surface_sample_count(),
            reuse: self.config.screen_ao == crate::production::ScreenAoMode::Ssao,
        }))
    }
}
