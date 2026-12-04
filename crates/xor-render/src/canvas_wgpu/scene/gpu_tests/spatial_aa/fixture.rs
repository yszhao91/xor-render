//! 全部图像从公开render取得；只初始化宿主输出，不替换生产HDR或AA纹理。
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, EnvironmentMode};
use crate::production::RenderAssetSnapshot;

pub(super) fn renderer(
    device: &wgpu::Device,
    mode: SpatialAaMode,
    limit: u64,
) -> WgpuCanvasRenderer {
    renderer_with_bloom(device, mode, limit, false)
}

pub(super) fn renderer_with_bloom(
    device: &wgpu::Device,
    mode: SpatialAaMode,
    limit: u64,
    bloom: bool,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        spatial_aa: mode,
        target_budget_bytes: limit,
        bloom: crate::production::BloomConfig {
            enabled: bloom,
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut scene, assets): (CanvasSceneSnapshot, RenderAssetSnapshot) =
        super::super::tangent_probe::fixture([1.0; 3], false, false, 1.0);
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.objects[0].material.inline_surface.unlit = true;
    scene.objects[0].material.inline_surface.base_color = [1.0; 4];
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    renderer
}

pub(super) fn request(
    id: &str,
    rect: PhysicalCanvasRect,
    profile: RenderCanvasProfile,
) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: id.into(),
        rect,
        profile,
        clear_color: [0.125, 0.25, 0.375, 1.0],
    }
}

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    extent: [u32; 2],
    requests: &[RenderCanvasRequest],
) -> Result<(wgpu::Texture, wgpu::CommandEncoder), crate::canvas_wgpu::CanvasRenderError> {
    let output = super::super::target_budget::support::texture(device, FORMAT, extent);
    let view = output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("空间AA宿主既有UI颜色"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.2,
                        b: 0.3,
                        a: 0.25,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    renderer.render(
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
        requests,
    )?;
    Ok((output, encoder))
}

pub(super) fn capture(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    requests: &[RenderCanvasRequest],
) -> Vec<u8> {
    let (output, encoder) = encode(renderer, device, queue, [64, 64], requests).unwrap();
    queue.submit([encoder.finish()]);
    super::super::image::pixels(&output, device, queue)
}

pub(super) fn save(name: &str, renderer: &WgpuCanvasRenderer, image: &[u8]) {
    super::super::image::save(name, "rgba", image);
    let report = serde_json::json!({
        "schema":"XOR_SPATIAL_AA_GPU_CONTRACT_V1", "status":"NEW_CONTRACT_NOT_PROFESSIONAL_ACCEPTANCE",
        "mode":"Fxaa", "color_domain":"tonemap_linear_to_perceptual_srgb_unorm_then_fxaa_then_linear",
        "target_format":"Rgba8UnormSrgb", "output_opaque_alpha":true,
        "diagnostics":renderer.diagnostics(),
        "performance":"UNMEASURED", "native_product":"UNVERIFIED"
    });
    super::super::image::save(name, "json", &serde_json::to_vec_pretty(&report).unwrap());
}
