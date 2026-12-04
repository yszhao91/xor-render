//! 从实际4×R8源逐sample读取；独立CPU max核对，不能用生产解析结果作自己的答案。
use super::*;
const PROBE: &str = r#"
@group(0) @binding(0) var source: texture_multisampled_2d<f32>;
@vertex fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let p = array<vec2<f32>, 3>(vec2(-1.,-1.), vec2(3.,-1.), vec2(-1.,3.));
    return vec4(p[index], 0., 1.);
}
@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(p.xy);
    return vec4(textureLoad(source,pixel,0).r, textureLoad(source,pixel,1).r,
        textureLoad(source,pixel,2).r, textureLoad(source,pixel,3).r);
}
"#;
pub(super) fn probe(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    source: &wgpu::TextureView,
    extent: [u32; 2],
) -> wgpu::Texture {
    let target = super::super::target_budget::support::texture(
        device,
        wgpu::TextureFormat::Rgba16Float,
        extent,
    );
    let view = target.create_view(&Default::default());
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("E69独立MSAA原件probe"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            count: None,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: true,
            },
        }],
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("E69实际Reactive源"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(source),
        }],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E69独立逐sample读取"),
        source: wgpu::ShaderSource::Wgsl(PROBE.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("E69独立读取pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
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
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("E69读取四个实际sample"),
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
    drop(pass);
    target
}
pub(super) fn check(capture: &capture::Capture, samples: u32) -> usize {
    assert_eq!(capture.reactive.len(), (EXTENT[0] * EXTENT[1]) as usize);
    let source = oracle::pixels(&capture.samples);
    let mut one_sample = 0;
    let mut reactive_pixels = 0;
    for (i, value) in capture.reactive.iter().copied().enumerate() {
        if samples == 4 {
            let values = source[i];
            assert!(values.iter().all(|v| *v == 0. || *v == 1.));
            let covered = values.iter().filter(|v| **v == 1.).count();
            one_sample += usize::from(covered == 1);
            assert_eq!(
                value,
                if covered == 0 { 0 } else { 255 },
                "Reactive必须取实际样本max而非平均"
            );
        }
        if value == 255 {
            reactive_pixels += 1;
            assert_eq!(
                &capture.candidate[i * 8..i * 8 + 8],
                &capture.current[i * 8..i * 8 + 8],
                "真实Blend覆盖必须保留当前HDR，不能混入旧Opaque历史"
            );
        }
    }
    assert!(reactive_pixels > 20);
    if samples == 4 {
        assert!(one_sample > 0, "必须实际观测仅一个sample覆盖的像素");
    }
    one_sample
}
