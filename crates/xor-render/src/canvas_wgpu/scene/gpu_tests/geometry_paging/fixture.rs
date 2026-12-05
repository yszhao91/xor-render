//! 同一实际Device两种页策略；公开生产入口，不替换HDR/Shadow/M1附件。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;
pub(super) const EXTENT: [u32; 2] = [97, 65];

pub(super) fn context(max_buffer: u64) -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("dx12") => wgpu::Backends::DX12,
        Ok("vulkan") => wgpu::Backends::VULKAN,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = GpuInstance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: Default::default(),
        backend_options: Default::default(),
        display: None,
    });
    let result = pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        |adapter| {
            let pair =
                wgpu::Features::MULTI_DRAW_INDIRECT_COUNT | wgpu::Features::INDIRECT_FIRST_INSTANCE;
            assert!(
                adapter.features().contains(pair),
                "本批需要真实获准的MDI，不静默跳过"
            );
            wgpu::DeviceDescriptor {
                required_features: pair,
                required_limits: wgpu::Limits {
                    max_buffer_size: max_buffer,
                    max_storage_buffer_binding_size: max_buffer,
                    max_storage_buffers_per_shader_stage: 8,
                    ..Default::default()
                },
                ..Default::default()
            }
        },
    ))
    .expect("闭合实际Instance/Adapter/Device能力工厂");
    assert_eq!(result.device().limits().max_buffer_size, max_buffer);
    assert!(result.supports_multi_draw_indexed_indirect());
    result
}

pub(super) fn config(page_bytes: u64, lod: bool, producer: bool) -> ProductionRendererConfig {
    ProductionRendererConfig {
        geometry_page_bytes: page_bytes,
        gpu_multi_draw: true,
        gpu_visibility: true,
        gpu_mesh_lod: lod,
        mesh_lod_screen_error_pixels: 0.5,
        gpu_occlusion_producer: producer,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        shadow_quality: if producer {
            ShadowQuality::Low
        } else {
            ShadowQuality::Disabled
        },
        default_directional_light_when_empty: producer,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut result = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    result.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    result.set_display_style(CanvasDisplayStyle::Shaded);
    result.set_scene(scene);
    result.set_assets(assets);
    result
}

pub(super) fn views() -> Vec<RenderCanvasRequest> {
    [
        (
            RenderCanvasProfile::Scene3D,
            PhysicalCanvasRect::new(0, 0, 41, 65),
        ),
        (
            RenderCanvasProfile::Game,
            PhysicalCanvasRect::new(43, 3, 25, 23),
        ),
        (
            RenderCanvasProfile::Cad,
            PhysicalCanvasRect::new(72, 0, 25, 65),
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(slot, (profile, rect))| RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: format!("paged-{slot}"),
        profile,
        rect,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    })
    .collect()
}

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    super::super::scene_msaa::fixture::encode(renderer, context, EXTENT, &views(), 1, true, true)
}

pub(super) fn draw(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) -> Capture {
    encode(renderer, context).unwrap().submit(context)
}

pub(super) fn equal(label: &str, actual: &Capture, reference: &Capture) {
    for (mode, capture) in [("actual", actual), ("reference", reference)] {
        super::super::image::save(&format!("{label}-{mode}"), "rgba", &capture.output);
        super::super::image::save(&format!("{label}-{mode}"), "rgba16f", &capture.hdr);
    }
    assert!(actual
        .hdr
        .as_chunks::<8>()
        .0
        .iter()
        .any(|pixel| pixel[..6].iter().any(|v| *v != 0)));
    assert_eq!(actual.output, reference.output, "{label}输出RGBA");
    assert_eq!(actual.hdr, reference.hdr, "{label}场景HDR");
}

pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) {
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    drop(renderer.upload_pool.begin(context.device()).unwrap());
}
