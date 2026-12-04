//! 通过真实Canvas提交资源和SceneUniform；等待仅在ignored GPU专项。
use super::*;

pub(super) fn prepare(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    snapshot: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    extent: [u32; 2],
    views: &[OcclusionViewDesc],
    gizmo: CanvasGizmoMode,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::with_config(
        device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_visibility: false,
            gpu_local_lights: false,
            shadow_quality: ShadowQuality::Disabled,
            bloom: crate::production::BloomConfig {
                enabled: false,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(gizmo);
    renderer.set_assets(assets);
    renderer.set_scene(snapshot);
    render(&mut renderer, device, queue, extent, views);
    renderer
}

pub(super) fn render(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    extent: [u32; 2],
    views: &[OcclusionViewDesc],
) {
    let texture = texture(device, extent, FORMAT);
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer
        .render(
            WgpuCanvasTarget {
                device,
                queue,
                encoder: &mut encoder,
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: extent[0],
                height: extent[1],
                sample_count: 1,
            },
            &fixture::requests(views),
        )
        .unwrap();
    queue.submit([encoder.finish()]);
    readback::wait(device);
}

pub(super) fn texture(
    device: &wgpu::Device,
    extent: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("M1扩展独立输出/主图深度"),
        size: wgpu::Extent3d {
            width: extent[0],
            height: extent[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
