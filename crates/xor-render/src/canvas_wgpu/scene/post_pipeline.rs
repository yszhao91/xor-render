//! 后处理管线创建与全屏绘制公共代码。

use crate::canvas::{PhysicalCanvasRect, RenderCanvasRequest};

pub(super) fn create_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor production post bind group layout"),
        entries: &[
            texture_entry(0),
            texture_entry(1),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(64),
                },
                count: None,
            },
        ],
    })
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            multisampled: false,
            view_dimension: wgpu::TextureViewDimension::D2,
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
        },
        count: None,
    }
}

pub(super) fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    fragment_entry: &str,
    format: wgpu::TextureFormat,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment_entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_fullscreen"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: sample_count,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_fullscreen(
    encoder: &mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    resolve_target: Option<&wgpu::TextureView>,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
    requests: &[RenderCanvasRequest],
    target_size: (u32, u32),
    label: &str,
    load_existing: bool,
    uniform_stride: u32,
    skip_cad: bool,
) -> crate::production::RenderWorkStats {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target,
            ops: wgpu::Operations {
                load: if load_existing {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                },
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    if uniform_stride == 0 {
        pass.set_bind_group(0, bind_group, &[0]);
    }
    let mut work = crate::production::RenderWorkStats {
        pipeline_bind_calls: 1,
        resource_bind_calls: u32::from(uniform_stride == 0),
        ..Default::default()
    };
    for (slot, request) in requests.iter().enumerate() {
        if skip_cad && request.profile == crate::canvas::RenderCanvasProfile::Cad {
            continue;
        }
        if uniform_stride != 0 {
            pass.set_bind_group(0, bind_group, &[slot as u32 * uniform_stride]);
            work.resource_bind_calls += 1;
        }
        set_fullscreen_scissor(&mut pass, request.rect, target_size);
        pass.draw(0..3, 0..1);
        work.fullscreen();
    }
    work
}

/// 后处理采样整张帧纹理，只用 scissor 限定 Canvas 输出区域。
pub(super) fn set_fullscreen_scissor(
    pass: &mut wgpu::RenderPass<'_>,
    rect: PhysicalCanvasRect,
    target_size: (u32, u32),
) {
    pass.set_viewport(
        0.0,
        0.0,
        target_size.0.max(1) as f32,
        target_size.1.max(1) as f32,
        0.0,
        1.0,
    );
    pass.set_scissor_rect(rect.x, rect.y, rect.width, rect.height);
}

pub(super) fn set_viewport(pass: &mut wgpu::RenderPass<'_>, rect: PhysicalCanvasRect) {
    pass.set_viewport(
        rect.x as f32,
        rect.y as f32,
        rect.width as f32,
        rect.height as f32,
        0.0,
        1.0,
    );
    pass.set_scissor_rect(rect.x, rect.y, rect.width, rect.height);
}
