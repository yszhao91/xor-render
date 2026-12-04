//! 同一个test-onlyPSO从真实五槽BG逐texel读取；生产采样Shader/格式权限保持原样。
use super::{fixture as f, *};
const SOURCE: &str = r#"
@fragment fn e54_texels(@builtin(position) p:vec4<f32>)->@location(0)vec4<u32>{
    let row=u32(p.y);let slot=(row/4u)%5u;let level=i32(row/20u);
    let uv=vec2<i32>(i32(p.x),i32(row%4u));
    var value=vec4<f32>(0.0);
    switch slot {
        case 0u:{if all(uv<vec2<i32>(textureDimensions(base_color_texture,level))){value=textureLoad(base_color_texture,uv,level);}}
        case 1u:{if all(uv<vec2<i32>(textureDimensions(normal_texture,level))){value=textureLoad(normal_texture,uv,level);}}
        case 2u:{if all(uv<vec2<i32>(textureDimensions(metallic_roughness_texture,level))){value=textureLoad(metallic_roughness_texture,uv,level);}}
        case 3u:{if all(uv<vec2<i32>(textureDimensions(occlusion_texture,level))){value=textureLoad(occlusion_texture,uv,level);}}
        default:{if all(uv<vec2<i32>(textureDimensions(emissive_texture,level))){value=textureLoad(emissive_texture,uv,level);}}
    }
    return bitcast<vec4<u32>>(value);
}"#;
pub(super) fn compare(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
) {
    let scene = &actual.scene;
    let device = context.device();
    let source =
        crate::canvas_wgpu::scene::pipeline::shader_source(scene.pipelines.storage_instances)
            + SOURCE;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E54 independent texel observer"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[
            Some(&scene.pipelines.uniform_layout),
            Some(&scene.pipelines.material_layout),
            Some(&scene.pipelines.lighting_layout),
        ],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("E54 same observer PSO"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_sky"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("e54_texels"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba32Uint,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let a = read(actual, context, &pipeline, "e54-decoded-texels-actual");
    let b = read(
        reference,
        context,
        &pipeline,
        "e54-decoded-texels-independent-reference",
    );
    assert_eq!(
        a, b,
        "五槽sRGB/linear三physical层全部texel须与独立bcdec恢复RGBA逐f32位一致"
    );
}
fn read(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    pipeline: &wgpu::RenderPipeline,
    label: &str,
) -> Vec<u8> {
    let scene = &renderer.scene;
    let paired = scene
        .materials
        .as_ref()
        .unwrap()
        .test_bindings_with_resources();
    let target = super::super::target_budget::support::texture(
        context.device(),
        wgpu::TextureFormat::Rgba32Uint,
        [4, 60],
    );
    let view = target.create_view(&Default::default());
    let mut encoder = context.device().create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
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
        pass.set_pipeline(pipeline);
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
    let raw =
        super::super::target_budget::support::read(&target, 16, context.device(), context.queue());
    super::super::image::save(label, "u32le", &raw);
    f::json(
        label,
        serde_json::json!({"extent":[4,60],"words":"RGBA32Uint; f32 bitcast; per mip20rows, per slot4rows",
        "actual_original_bg_lease_fees":paired[0].1.iter().map(|l|(l.id(),l.bytes())).collect::<Vec<_>>(),
        "reference_boundary":"independent bcdec decoded bytes uploaded normally, no actual tail cache CPU mirror"}),
    );
    drop(paired);
    raw
}
