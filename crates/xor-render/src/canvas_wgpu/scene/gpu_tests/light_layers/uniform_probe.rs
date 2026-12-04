//! 沿完整production组装读取真实Scene640；保留UNIFORM原usage，输出原整数。
use super::*;
use std::num::NonZeroU64;

pub(super) fn encode(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    encoder: &mut wgpu::CommandEncoder,
) -> wgpu::Texture {
    let device = context.device();
    let source = format!(
        "{}\n{}",
        crate::canvas_wgpu::scene::pipeline::shader_source(false),
        r#"
@fragment fn e51_uniform(@builtin(position) p:vec4<f32>)->@location(0) vec4<u32> {
    if u32(p.x)==0u {return vec4<u32>(scene.directional_direction.mask,scene.directional_radiance.mask,0u,0u);}
    return scene.local_illumination_masks;
}"#
    );
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E51 actual Scene640 integer probe"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(
                    super::super::super::parameters::SCENE_PARAMS_SIZE,
                ),
            },
            count: None,
        }],
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: renderer.scene.view_uniforms.buffer(),
                offset: 0,
                size: NonZeroU64::new(super::super::super::parameters::SCENE_PARAMS_SIZE),
            }),
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let format = wgpu::TextureFormat::Rgba32Uint;
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("E51 integer Uniform observer"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_sky"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("e51_uniform"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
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
    let texture = super::super::target_budget::support::texture(device, format, [2, 1]);
    let view = texture.create_view(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("actual typed masks read"),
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
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    texture
}
pub(super) fn read(context: &Arc<GpuContext>, texture: &wgpu::Texture, label: &str) -> Vec<u32> {
    let device = context.device();
    let raw = super::super::target_budget::support::read(texture, 16, device, context.queue());
    let actual: Vec<_> = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    super::super::image::save(&format!("{label}-scene512"), "u32le", &raw);
    actual
}
pub(super) fn verify(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
) {
    let mut encoder = context.device().create_command_encoder(&Default::default());
    let texture = encode(renderer, context, &mut encoder);
    context.queue().submit([encoder.finish()]);
    let actual = read(context, &texture, label);
    let sun = scene
        .lights
        .iter()
        .find(|light| light.kind == CanvasLightKind::Directional)
        .unwrap();
    let mut expected = vec![
        sun.illumination_mask.bits(),
        sun.shadow_caster_mask.bits(),
        0,
        0,
    ];
    expected.extend(
        scene
            .lights
            .iter()
            .filter(|light| light.kind != CanvasLightKind::Directional)
            .take(4)
            .map(|light| light.illumination_mask.bits()),
    );
    expected.resize(8, u32::MAX);
    super::super::image::save(&format!("{label}-scene512"),"json",&serde_json::to_vec_pretty(&serde_json::json!({"expected":expected,"actual":actual,"fields":"illumination/caster/0/0/fallback4"})).unwrap());
    assert_eq!(actual, expected, "真实Uniform完整32位整数");
}
