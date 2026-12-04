//! 原五槽BG的actual texel FS探针；RGBA32Uint保存sRGB/linear解码原f32 bits。
use super::{fixture as f, *};
mod read;
const SOURCE: &str = r#"
@fragment fn e55_texels(@builtin(position) p:vec4<f32>)->@location(0)vec4<u32>{
    let row=u32(p.y);let slot=row%5u;let level=i32(row/5u);
    let uv=vec2<i32>(i32(p.x),0);var value=vec4<f32>(0.0);
    switch slot {
        case 0u:{if level<i32(textureNumLevels(base_color_texture)){if all(uv<vec2<i32>(textureDimensions(base_color_texture,level))){value=textureLoad(base_color_texture,uv,level);}}}
        case 1u:{if level<i32(textureNumLevels(normal_texture)){if all(uv<vec2<i32>(textureDimensions(normal_texture,level))){value=textureLoad(normal_texture,uv,level);}}}
        case 2u:{if level<i32(textureNumLevels(metallic_roughness_texture)){if all(uv<vec2<i32>(textureDimensions(metallic_roughness_texture,level))){value=textureLoad(metallic_roughness_texture,uv,level);}}}
        case 3u:{if level<i32(textureNumLevels(occlusion_texture)){if all(uv<vec2<i32>(textureDimensions(occlusion_texture,level))){value=textureLoad(occlusion_texture,uv,level);}}}
        default:{if level<i32(textureNumLevels(emissive_texture)){if all(uv<vec2<i32>(textureDimensions(emissive_texture,level))){value=textureLoad(emissive_texture,uv,level);}}}
    }
    return bitcast<vec4<u32>>(value);
}"#;

pub(super) fn compare(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) {
    let s = &actual.scene;
    let d = context.device();
    let source =
        crate::canvas_wgpu::scene::pipeline::shader_source(s.pipelines.storage_instances) + SOURCE;
    let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E55 same original BG observer"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[
            Some(&s.pipelines.uniform_layout),
            Some(&s.pipelines.material_layout),
            Some(&s.pipelines.lighting_layout),
        ],
        immediate_size: 0,
    });
    let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("E55 independent golden same observer PSO"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_sky"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("e55_texels"),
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
    let a = read::read(actual, context, &pipeline, &format!("{label}-actual"));
    let b = read::read(reference, context, &pipeline, &format!("{label}-golden"));
    assert_eq!(
        a, b,
        "五槽所有mip texel与独立手写黄金须严格f32bit一致，含sRGB解码"
    );
}
