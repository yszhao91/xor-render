//! 同一实际Context/Queue与生产renderer；reference仅抑制获准Count，不更换PSO或索引模式。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;

pub(in crate::canvas_wgpu::scene::gpu_tests) const EXTENT: [u32; 2] = [97, 65];

pub(in crate::canvas_wgpu::scene::gpu_tests) fn context() -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = GpuInstance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: Default::default(),
        backend_options: Default::default(),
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
            assert!(adapter.features().contains(required));
            let timestamps =
                wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
            let requested = required
                | if adapter.features().contains(timestamps) {
                    timestamps
                } else {
                    wgpu::Features::empty()
                };
            wgpu::DeviceDescriptor {
                required_features: requested,
                required_limits: wgpu::Limits {
                    max_storage_buffers_per_shader_stage: 8,
                    ..Default::default()
                },
                ..Default::default()
            }
        },
    ))
    .expect("本专项需要真实Count/FIRST许可，不静默跳过");
    eprintln!(
        "E59实际GPU {:?}; features={:?}; limits={:?}; fixed_mdi={}; count={:?}",
        context.adapter().get_info(),
        context.device().features(),
        context.device().limits(),
        context.supports_multi_draw_indexed_indirect(),
        context.indexed_indirect_count_support()
    );
    assert!(context.supports_multi_draw_indexed_indirect());
    context
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn config(
    lod: bool,
    spatial: bool,
) -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_multi_draw: true,
        gpu_visibility: true,
        gpu_mesh_lod: lod,
        gpu_spatial_visibility: spatial,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        geometry_page_bytes: 8192,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        mesh_lod_screen_error_pixels: 0.5,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    fixed: bool,
) -> WgpuCanvasRenderer {
    let mut result = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    result.scene.draw_count_limit = if fixed {
        None
    } else {
        result
            .scene
            .draw_count_limit
            .map(|cap| std::num::NonZeroU32::new(cap.get().min(3)).unwrap())
    };
    result.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    result.set_display_style(CanvasDisplayStyle::Shaded);
    result.set_assets(assets);
    result.set_scene(scene);
    result
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    views: &[RenderCanvasRequest],
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    super::super::scene_msaa::fixture::encode(renderer, context, EXTENT, views, 1, true, true)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    views: &[RenderCanvasRequest],
) -> Capture {
    encode(renderer, context, views).unwrap().submit(context)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn equal(
    label: &str,
    actual: &Capture,
    reference: &Capture,
) {
    super::super::data_layers::fixture::equal(label, actual, reference);
}

pub(super) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}

pub(super) fn words(context: &Arc<GpuContext>, buffer: &wgpu::Buffer, label: &str) -> Vec<u32> {
    super::super::data_layers::fixture::words(context, buffer, label)
}
