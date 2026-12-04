//! 独立标准0..1透视的实际Depth32Float参考；仅验证固定夹具的量化，不替换引擎。
use super::*;
pub(super) fn read(context: &xor_gpu::GpuContext) -> [f32; 2] {
    let (n, f) = (f64::from(fixture::NEAR), f64::from(fixture::FAR));
    let a = (f / (f - n)) as f32;
    let b = (n * f / (f - n)) as f32;
    let shader = context.device().create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E67 independent standard perspective Depth32Float"),
        source: wgpu::ShaderSource::Wgsl(format!(r#"
const A: f32 = {a:.16};
const B: f32 = {b:.16};
const D = array<f32, 2>({d0:.9}, {d1:.9});
@vertex fn vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) j: u32) -> @builtin(position) vec4<f32> {{
    let p = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    let s = D[j];
    return vec4(p[i] * s, A * s - B, s);
}}
"#, d0=fixture::DISTANCES[0],d1=fixture::DISTANCES[1]).into()),
    });
    let texture = context.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("E67 standard quantization actual depth"),
        size: wgpu::Extent3d {
            width: 2,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let pipeline = context
        .device()
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("E67 standard-only numeric reference"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
    let mut encoder = context.device().create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("E67 actual standard depth pair"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        for index in 0..2 {
            pass.set_viewport(index as f32, 0.0, 1.0, 1.0, 0.0, 1.0);
            pass.set_scissor_rect(index, 0, 1, 1);
            pass.draw(0..3, index..index + 1);
        }
    }
    context.queue().submit([encoder.finish()]);
    super::super::target_budget::support::wait(context.device());
    let bytes =
        super::super::target_budget::support::read(&texture, 4, context.device(), context.queue());
    super::super::image::save("e67-standard-depth-pair", "depth32", &bytes);
    let values = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| f32::from_le_bytes(*v))
        .collect::<Vec<_>>();
    assert_eq!(values.len(), 2);
    [values[0], values[1]]
}
