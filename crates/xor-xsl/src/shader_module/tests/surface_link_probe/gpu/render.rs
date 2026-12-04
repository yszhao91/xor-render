//! 原共同Frame公开API提交；本微验只保局部实际资源直到有限等待/读回结束。
use std::{borrow::Cow, sync::Arc, time::Duration};
use xor_gpu::GpuContext;

pub(super) fn read(
    context: &Arc<GpuContext>,
    module: naga::Module,
) -> Result<(Vec<u8>, u64), String> {
    context.ensure_available().map_err(|e| e.to_string())?;
    let device = context.device();
    let format = wgpu::TextureFormat::Rgba32Float;
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    if !context
        .format_features(format)
        .allowed_usages
        .contains(usage)
    {
        return Err("实际格式不支持RGBA32Float附件/读回，不作低精度回退".into());
    }
    let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = (|| {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("XSL actual linked anonymous IR"),
            source: wgpu::ShaderSource::Naga(Cow::Owned(module)),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("XSL IR probe no-resource layout"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("XSL linked IR fullscreen proof"),
            layout: Some(&layout),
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
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let extent = wgpu::Extent3d {
            width: 7,
            height: 5,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("XSL 7x5 RGBA32Float proof"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("XSL 5x256 physical pitch readback"),
            size: 5 * 256,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut frame = context.create_frame_encoder(Some("XSL linked IR original common frame"));
        {
            let mut pass = frame
                .encoder_mut()
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("XSL linked IR full viewport"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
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
            pass.set_viewport(0., 0., 7., 5., 0., 1.);
            pass.set_scissor_rect(0, 0, 7, 5);
            pass.draw(0..3, 0..1);
        }
        frame.encoder_mut().copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(5),
                },
            },
            extent,
        );
        let receipt = context
            .submit_frame(frame.finish())
            .map_err(|e| e.to_string())?;
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        staging
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |mapped| {
                let _ = sender.send(mapped);
            });
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(receipt.submission_index().clone()),
                timeout: Some(Duration::from_secs(30)),
            })
            .map_err(|e| format!("实际GPU有限等待失败：{e}"))?;
        receiver
            .recv_timeout(Duration::from_secs(10))
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        context.ensure_available().map_err(|e| e.to_string())?;
        let actual = {
            let mapped = staging.slice(..).get_mapped_range();
            let mut tight = Vec::with_capacity(7 * 5 * 16);
            for row in mapped.as_chunks::<256>().0.iter().take(5) {
                tight.extend_from_slice(&row[..112]);
            }
            tight
        };
        staging.unmap();
        Ok((actual, receipt.sequence()))
    })();
    // 三scope即使前面失败也全部pop，保存真实Device原错误，不发布有效零图。
    let failures = [
        pollster::block_on(validation.pop()),
        pollster::block_on(internal.pop()),
        pollster::block_on(oom.pop()),
    ]
    .into_iter()
    .flatten()
    .map(|e| e.to_string())
    .collect::<Vec<_>>();
    if failures.is_empty() {
        result
    } else {
        Err(failures.join("\n"))
    }
}
