//! 私有64²附件沿原draw_hdr重放；测量Line深度的变体仅用于独立附件。
use super::*;
use crate::canvas_wgpu::{scene::targets::FrameTargets, uploads::FrameUploadPool};

pub(super) struct Capture {
    pub hdr: Vec<u8>,
    pub depth: Vec<u8>,
    pub work: crate::production::RenderWorkStats,
}

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("coplanar diagnostic private attachment"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

pub(super) fn capture(
    renderer: &mut WgpuCanvasRenderer,
    context: &xor_gpu::GpuContext,
    request: &RenderCanvasRequest,
    style: CanvasDisplayStyle,
) -> Capture {
    let device = context.device();
    let queue = context.queue();
    let hdr = texture(device, wgpu::TextureFormat::Rgba16Float);
    let depth = texture(device, wgpu::TextureFormat::Depth32Float);
    let mut targets = FrameTargets::new_probe_targets(device, 64, 64);
    targets.hdr = hdr.create_view(&Default::default());
    targets.depth = depth.create_view(&Default::default());
    let views = super::super::view_plan::resolve(renderer, std::slice::from_ref(request), [64, 64]);
    assert_eq!(views.views().len(), 1);
    let scene = &mut renderer.scene;
    let mut pool = FrameUploadPool::new(device, 65536, 8);
    let mut uploads = pool.begin(device).unwrap();
    uploads
        .prepare(device, scene.frame_uniform_staging_bytes(&views))
        .unwrap();
    let mut encoder = device.create_command_encoder(&Default::default());
    scene.write_scene_params(&mut encoder, &mut uploads, &views, &Default::default(), 0.0);
    let work = scene.draw_hdr(
        &mut encoder,
        &mut uploads,
        &targets,
        &views,
        style,
        Default::default(),
    );
    uploads.finish(&mut encoder);
    queue.submit([encoder.finish()]);
    Capture {
        hdr: super::super::image::bytes(&hdr, device, queue, 8),
        depth: super::super::image::bytes(&depth, device, queue, 4),
        work,
    }
}

/// 复用同一原ShaderModule/Layout/位置入口、vertex_buffers与ReverseZ状态。
/// 私有Line-only附件允许写depth；调用方分别测量原线深度与owner平面深度。
pub(super) fn line_depth_pipeline(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    fragment_entry: &'static str,
) -> wgpu::RenderPipeline {
    let p = &renderer.scene.pipelines;
    let buffers = crate::canvas_wgpu::scene::pipeline::passes::vertex_buffers(device);
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("coplanar edge depth measurement; private diagnostic only"),
        layout: Some(&p.scene_layout),
        vertex: wgpu::VertexState {
            module: &p.shader,
            entry_point: Some(if fragment_entry == "fs_edge_owner" {
                "vs_edge_owner"
            } else {
                "vs_scene"
            }),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(crate::canvas_wgpu::scene::pipeline::passes::camera_depth_state(true)),
        multisample: wgpu::MultisampleState {
            count: 1,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &p.shader,
            entry_point: Some(fragment_entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn save(name: &str, capture: &Capture) {
    super::super::image::save(name, "hdr16f", &capture.hdr);
    super::super::image::save(name, "depth32f", &capture.depth);
}
