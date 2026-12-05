//! 测试只读实际生产Main Depth；像素load不需Storage，覆盖属性降级设备。
use super::*;
pub(super) fn read(
    renderer: &WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
) -> Vec<u8> {
    let device = context.device();
    let queue = context.queue();
    let source = &renderer.scene.targets.as_ref().unwrap().depth;
    assert_eq!(
        (
            source.texture().width(),
            source.texture().height(),
            source.texture().sample_count()
        ),
        (96, 48, 1)
    );
    let result = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Read actual Main depth"),
        size: wgpu::Extent3d {
            width: 96,
            height: 48,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = result.create_view(&Default::default());
    let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor {label:Some("Read actual Main depth"),source:wgpu::ShaderSource::Wgsl("@group(0) @binding(0) var source:texture_depth_2d; @vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {let p=array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));return vec4<f32>(p[i],0.,1.);} @fragment fn fs(@builtin(position) p:vec4<f32>)->@location(0) f32 {return textureLoad(source,vec2<i32>(p.xy),0);}".into())});
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::R32Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(source),
        }],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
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
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    queue.submit([encoder.finish()]);
    let bytes = super::super::target_budget::support::read(&result, 4, device, queue);
    assert_eq!(bytes.len(), 96 * 48 * 4);
    assert!(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .any(|b| f32::from_le_bytes(*b) > 0.));
    bytes
}
