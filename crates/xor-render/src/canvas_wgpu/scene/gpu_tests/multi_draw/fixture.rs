//! actual owner和共享颜色/HDR捕获；reference只切提交策略，不改Shader材质与光栅质量。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;

pub(super) const EXTENT: [u32; 2] = [97, 65];

pub(super) fn context() -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = GpuInstance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        backend_options: wgpu::BackendOptions::default(),
        display: None,
    });
    let context = pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        |adapter| {
            let required =
                wgpu::Features::MULTI_DRAW_INDIRECT_COUNT | wgpu::Features::INDIRECT_FIRST_INSTANCE;
            assert!(
                adapter.features().contains(required),
                "本专项需要真实获准的COUNT/FIRST_INSTANCE，缺失不能冒充GPU通过"
            );
            wgpu::DeviceDescriptor {
                required_features: required,
                required_limits: wgpu::Limits {
                    max_storage_buffers_per_shader_stage: 8,
                    ..Default::default()
                },
                ..Default::default()
            }
        },
    ))
    .expect("真实多绘制需要closed Instance/Adapter/Device工厂");
    eprintln!(
        "真实多绘制GPU：{:?} enabled={:?} flags={:?}",
        context.adapter().get_info(),
        context.device().features(),
        context.known_instance_flags()
    );
    assert!(context.supports_multi_draw_indexed_indirect());
    context
}

pub(super) fn config(lod: bool, multi: bool, msaa: SceneMsaaMode) -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_multi_draw: multi,
        gpu_mesh_lod: lod,
        gpu_visibility: true,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        scene_msaa: msaa,
        mesh_lod_screen_error_pixels: 0.5,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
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
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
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
        id: format!("mdi-{slot}"),
        profile,
        rect,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    })
    .collect()
}

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Pending {
    super::super::scene_msaa::fixture::encode(renderer, context, EXTENT, requests, 1, true, true)
        .unwrap()
}

pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Capture {
    encode(renderer, context, requests).submit(context)
}

pub(super) fn equal(label: &str, actual: &Capture, reference: &Capture) {
    for (suffix, capture) in [("actual", actual), ("reference", reference)] {
        super::super::image::save(&format!("{label}-{suffix}"), "rgba", &capture.output);
        super::super::image::save(&format!("{label}-{suffix}"), "rgba16f", &capture.hdr);
    }
    assert!(
        actual
            .hdr
            .as_chunks::<8>()
            .0
            .iter()
            .any(|pixel| pixel[..6].iter().any(|v| *v != 0)),
        "{label}须含真实非零HDR"
    );
    assert_eq!(actual.output, reference.output, "{label}输出RGBA");
    assert_eq!(actual.hdr, reference.hdr, "{label}场景HDR");
}

pub(super) fn diagnostics(label: &str, renderer: &WgpuCanvasRenderer) {
    super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(renderer.diagnostics()).unwrap(),
    );
}
