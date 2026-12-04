//! 同一closed Context与真实主图；reference只移除隐藏对象，不模拟GPU过滤。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;
pub(super) const EXTENT: [u32; 2] = [97, 65];

pub(in crate::canvas_wgpu::scene::gpu_tests) fn context(attributes: bool) -> Arc<GpuContext> {
    context_with_attributes_limit(attributes, 16)
}

/// Attributes实际限额用于location13的前置拒绝；不是伪造能力token。
pub(in crate::canvas_wgpu::scene::gpu_tests) fn context_with_attributes_limit(
    attributes: bool,
    max_attributes: u32,
) -> Arc<GpuContext> {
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
    let context = pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        |adapter| {
            let features = if attributes {
                wgpu::Features::empty()
            } else {
                let required = wgpu::Features::MULTI_DRAW_INDIRECT_COUNT
                    | wgpu::Features::INDIRECT_FIRST_INSTANCE;
                assert!(
                    adapter.features().contains(required),
                    "本合同需要真实获准MDI，不能静默跳过"
                );
                required
            };
            wgpu::DeviceDescriptor {
                required_features: features,
                required_limits: wgpu::Limits {
                    max_storage_buffers_per_shader_stage: if attributes { 0 } else { 8 },
                    max_vertex_attributes: max_attributes,
                    ..Default::default()
                },
                ..Default::default()
            }
        },
    ))
    .expect("实际Instance/Adapter/Device闭合工厂");
    eprintln!(
        "E49实际GPU：attributes={attributes} adapter={:?} features={:?} limits={:?} supports_mdi={}",
        context.adapter().get_info(),
        context.device().features(),
        context.device().limits(),
        context.supports_multi_draw_indexed_indirect()
    );
    context
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_multi_draw: true,
        gpu_visibility: true,
        gpu_mesh_lod: true,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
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

pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut result = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    result.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    result.set_display_style(CanvasDisplayStyle::Shaded);
    result.set_assets(assets);
    result.set_scene(scene);
    result
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn data() -> (CanvasSceneSnapshot, RenderAssetSnapshot)
{
    (
        super::super::lod::fixture::scene(),
        super::super::lod::fixture::assets(),
    )
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn mask(scene: &mut CanvasSceneSnapshot, bits: u32) {
    scene
        .camera
        .as_mut()
        .expect("本合同使用实际快照相机")
        .cull_mask = CanvasLayerMask::from_bits(bits);
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn views() -> Vec<RenderCanvasRequest> {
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
        id: format!("layers-{slot}"),
        profile,
        rect,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    })
    .collect()
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    super::super::scene_msaa::fixture::encode(renderer, context, EXTENT, &views(), 1, true, true)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
) -> Capture {
    encode(renderer, context).unwrap().submit(context)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn save(
    label: &str,
    renderer: &WgpuCanvasRenderer,
    capture: &Capture,
) {
    super::super::image::save(label, "rgba", &capture.output);
    super::super::image::save(label, "rgba16f", &capture.hdr);
    super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(renderer.diagnostics()).unwrap(),
    );
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn equal(
    label: &str,
    actual: &Capture,
    reference: &Capture,
) {
    super::super::image::save(&format!("{label}-actual"), "rgba", &actual.output);
    super::super::image::save(&format!("{label}-reference"), "rgba", &reference.output);
    super::super::image::save(&format!("{label}-actual"), "rgba16f", &actual.hdr);
    super::super::image::save(&format!("{label}-reference"), "rgba16f", &reference.hdr);
    assert_eq!(actual.output, reference.output, "{label}真实输出RGBA");
    assert_eq!(actual.hdr, reference.hdr, "{label}真实场景HDR");
}

/// 保存真实Buffer字节对应u32；所有期望由作者输入独立给出。
pub(in crate::canvas_wgpu::scene::gpu_tests) fn words(
    context: &Arc<GpuContext>,
    buffer: &wgpu::Buffer,
    label: &str,
) -> Vec<u32> {
    let result = super::super::visibility::read_buffer(
        context.device(),
        context.queue(),
        buffer,
        0,
        buffer.size(),
    );
    super::super::image::save(label, "u32le", bytemuck::cast_slice(&result));
    result
}
