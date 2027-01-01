//! 半分辨率云积分与原尺寸天空合成。只临时写本帧候选，不触碰上一提交的历史。
use super::super::super::{
    cloud_volume,
    pipeline::{moon, passes, sky_common},
    targets::HDR_FORMAT,
    ScenePipelines, SceneRenderer,
};
use crate::{
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan},
    production::RenderWorkStats,
};

pub(super) struct CloudPrograms {
    trace: wgpu::RenderPipeline,
    pub(super) history: Option<wgpu::BindGroupLayout>,
    solar_supported: bool,
    composite: wgpu::RenderPipeline,
    textured: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    pub(super) sampler: wgpu::Sampler,
}

impl CloudPrograms {
    pub(super) fn new(device: &wgpu::Device, pipelines: &ScenePipelines) -> Self {
        let field = concat!(
            include_str!("../../cloud_volume/sun_grid.wgsl"),
            include_str!("../../cloud_volume/sun_write.wgsl")
        );
        let source = sky_common() + "\n" + field + include_str!("cloud_pass.wgsl");
        let source = super::cloud_history::trace_source(source);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor cloud transport"),
            source: wgpu::ShaderSource::Wgsl(
                cloud_volume::compose(source, &device.limits()).into(),
            ),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let entries = [
            entry(
                0,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(
                1,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
        ];
        let history = super::cloud_history::layout(device, &entries);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor sky cloud inputs"),
            entries: &entries,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Xor cloud bilinear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let pso = |bind_group_layouts: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Xor cloud stage"),
                bind_group_layouts,
                immediate_size: 0,
            })
        };
        let scene = Some(&pipelines.uniform_layout);
        let trace_layout = match &history {
            Some(old) => pso(&[scene, Some(old)]),
            None => pso(&[scene]),
        };
        let trace = passes::render_pipeline(
            device,
            "Xor trace clouds",
            &shader,
            &trace_layout,
            "vs_sky",
            Some("fs_cloud_trace"),
            &[],
            Some(HDR_FORMAT),
            None,
            Default::default(),
            None,
            None,
            1,
        );
        let composite = passes::background_pipeline(
            device,
            &shader,
            &pso(&[scene, Some(&layout)]),
            "Xor sky clouds",
            "fs_cloud_composite",
            pipelines.surface_sample_count(),
            true,
        );
        // 原始月面贴图和采样器继续独占第1组。合成时的导数必须取自全尺寸像素。
        let source = moon::source()
            + "\n"
            + field
            + &include_str!("cloud_pass.wgsl").replace("@group(1)", "@group(2)");
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor cloud transport with lunar textures"),
            source: wgpu::ShaderSource::Wgsl(
                cloud_volume::compose(source, &device.limits()).into(),
            ),
        });
        let moon = moon::texture_layout(device);
        let textured = passes::background_pipeline(
            device,
            &shader,
            &pso(&[scene, Some(&moon), Some(&layout)]),
            "Xor sky textured clouds",
            "fs_cloud_composite",
            pipelines.surface_sample_count(),
            true,
        );
        Self {
            trace,
            history,
            solar_supported: cloud_volume::solar_supported(&device.limits()),
            textured,
            composite,
            layout,
            sampler,
        }
    }
    pub(super) fn bind(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor sky current cloud transport"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }
}

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn cloud_composite(
        &self,
    ) -> Option<(&wgpu::RenderPipeline, &wgpu::BindGroup)> {
        let group = self.temporal_aa.bindings.as_ref()?.clouds.as_ref()?;
        let clouds = &self.temporal_aa.program.as_ref()?.clouds;
        Some((
            if self.moon_bindings.is_some() {
                &clouds.textured
            } else {
                &clouds.composite
            },
            group,
        ))
    }

    /// 只在原本就有 CloudTrace 和 AO 的单视图复用同帧候选。半屏外至少留出 256² 像素。
    pub(in crate::canvas_wgpu::scene) fn solar_field_active(&self, views: &FrameViewsPlan) -> bool {
        let [view] = views.views() else {
            return false;
        };
        view.rect.width >= 1024
            && view.rect.height >= 512
            && self.pipelines.cloud_volume.is_some()
            && self.temporal_color_bindings().is_some_and(|c| c.clouds)
            && self
                .temporal_aa
                .program
                .as_ref()
                .is_some_and(|p| p.clouds.solar_supported)
            && self.screen_ao_lighting_snapshot().is_some()
    }

    pub(in crate::canvas_wgpu::scene) fn encode_half_clouds(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        views: &FrameViewsPlan,
    ) -> RenderWorkStats {
        let view = &views.views()[0];
        let bindings = self
            .temporal_aa
            .bindings
            .as_ref()
            .expect("云积分须准入同帧时序候选");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor half resolution cloud transport"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: bindings.color.cloud_target().0,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.temporal_aa.program.as_ref().unwrap().clouds.trace);
        let lights = self.light_binding(view.output_slot as usize);
        lights.retain_resources(uploads);
        pass.set_bind_group(
            0,
            lights.gpu(),
            &[self.view_uniforms.offset(view.output_slot)],
        );
        if let Some(history) = &bindings.cloud_history {
            pass.set_bind_group(1, history, &[]);
        }
        pass.set_viewport(
            0.,
            0.,
            view.rect.width.div_ceil(2) as f32,
            view.rect.height.div_ceil(2) as f32,
            0.,
            1.,
        );
        pass.draw(0..3, 0..1);
        let mut work = RenderWorkStats::default();
        work.pipeline_bind_calls += 1;
        work.resource_bind_calls += 1 + u32::from(bindings.cloud_history.is_some());
        work.fullscreen();
        if self.solar_field_active(views) {
            pass.set_viewport(view.rect.width.div_ceil(2) as f32, 0., 256., 256., 0., 1.);
            pass.draw(0..3, 0..1);
            work.fullscreen();
        }
        work
    }
}
