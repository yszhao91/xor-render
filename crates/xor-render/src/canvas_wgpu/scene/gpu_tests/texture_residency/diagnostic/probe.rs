//! 单一实际PSO读取两侧原材质BG；RGBA32Uint保留返回f32的原位模式。
use super::{f, schema, *};
use crate::canvas_wgpu::scene::gpu_tests::{image, target_budget::support};

pub(super) struct Probe {
    pipeline: wgpu::RenderPipeline,
}

impl Probe {
    pub(super) fn new(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>) -> Self {
        let scene = &renderer.scene;
        let source =
            crate::canvas_wgpu::scene::pipeline::shader_source(scene.pipelines.storage_instances)
                + &include_str!("probe.wgsl").replace("__INPUTS__", &schema::wgsl_inputs());
        let shader = context
            .device()
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("E52独立采样域诊断"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
        let layout = context
            .device()
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[
                    Some(&scene.pipelines.uniform_layout),
                    Some(&scene.pipelines.material_layout),
                    Some(&scene.pipelines.lighting_layout),
                ],
                immediate_size: 0,
            });
        let pipeline = context
            .device()
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("E52 actual/FullView共用一个probe PSO"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_sky"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("e52_sampling_domain"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba32Uint,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        Self { pipeline }
    }

    pub(super) fn read(
        &self,
        renderer: &WgpuCanvasRenderer,
        context: &Arc<GpuContext>,
        label: &str,
    ) -> Vec<u32> {
        let scene = &renderer.scene;
        let materials = scene.materials.as_ref().unwrap();
        let paired = materials.test_bindings_with_resources();
        assert_eq!(paired.len(), 1, "单材质诊断必须读取唯一真实BG");
        let texture = support::texture(
            context.device(),
            wgpu::TextureFormat::Rgba32Uint,
            [schema::WIDTH, schema::HEIGHT],
        );
        let view = texture.create_view(&Default::default());
        let mut encoder = context.device().create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("E52原实际材质绑定采样域"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(
                0,
                scene.uniform_bind_group.gpu(),
                &[scene.view_uniforms.offset(0)],
            );
            pass.set_bind_group(1, &paired[0].0, &[]);
            pass.set_bind_group(2, scene.lighting_bindings_for_view(0), &[]);
            pass.draw(0..3, 0..1);
        }
        context.queue().submit([encoder.finish()]);
        let raw = support::read(&texture, 16, context.device(), context.queue());
        image::save(label, "u32le", &raw);
        let words = raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|value| u32::from_le_bytes(*value))
            .collect::<Vec<_>>();
        f::json(
            label,
            serde_json::json!({
                "schema":"XOR_E52_SAMPLING_DOMAIN_RAW_V1", "width":schema::WIDTH,
                "height":schema::HEIGHT, "pixel_format":"RGBA32Uint",
                "byte_order":"u32 little endian; sampled values are f32 bitcast",
                "words":words,
                "actual_bg_leases":paired[0].1.iter().map(|l|(l.id(),l.bytes())).collect::<Vec<_>>(),
            }),
        );
        // paired原BG和全部票据保持到submit+回读结束，不增加生产资源权限。
        drop(paired);
        words
    }
}
