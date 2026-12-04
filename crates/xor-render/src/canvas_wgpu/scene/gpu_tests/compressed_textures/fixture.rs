//! 每个Context由真实Instance闭合创建；reference同Device，负合同实际不授权BC。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;
pub(super) const EXTENT: [u32; 2] = [64, 64];
pub(super) fn context(bc: bool) -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("dx12") => wgpu::Backends::DX12,
        Ok("vulkan") => wgpu::Backends::VULKAN,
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
            let features = wgpu::Features::MULTI_DRAW_INDIRECT_COUNT
                | wgpu::Features::INDIRECT_FIRST_INSTANCE
                | if bc {
                    wgpu::Features::TEXTURE_COMPRESSION_BC
                } else {
                    wgpu::Features::empty()
                };
            assert!(
                adapter.features().contains(features),
                "真实GPU必须支持本合同，不能静默跳过"
            );
            wgpu::DeviceDescriptor {
                required_features: features,
                required_limits: wgpu::Limits {
                    max_storage_buffers_per_shader_stage: 8,
                    max_vertex_attributes: 16,
                    ..Default::default()
                },
                ..Default::default()
            }
        },
    ))
    .unwrap();
    assert_eq!(
        context
            .device()
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC),
        bc
    );
    eprintln!(
        "E54 actual adapter={:?} features={:?} limits={:?} requested_bc={bc}",
        context.adapter().get_info(),
        context.device().features(),
        context.device().limits()
    );
    context
}
pub(super) fn config(encoding: MaterialTextureEncodingPolicy) -> ProductionRendererConfig {
    ProductionRendererConfig {
        material_texture_residency: MaterialTextureResidencyPolicy::MaxDimension(4),
        material_texture_encoding: encoding,
        gpu_visibility: true,
        gpu_mesh_lod: true,
        gpu_multi_draw: true,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Low,
        bloom: BloomConfig {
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
    super::super::data_layers::fixture::renderer(context, scene, assets, config)
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    visible: bool,
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "e54-bc7".into(),
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0, 0.0, 0.0, 1.0],
        view_camera: None,
    };
    super::super::scene_msaa::fixture::encode(
        renderer,
        context,
        EXTENT,
        if visible {
            std::slice::from_ref(&request)
        } else {
            &[]
        },
        1,
        true,
        visible,
    )
}
pub(super) fn draw(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) -> Capture {
    encode(renderer, context, true).unwrap().submit(context)
}
pub(super) fn equal(label: &str, actual: &Capture, reference: &Capture) {
    super::super::data_layers::fixture::equal(label, actual, reference);
    assert!(
        actual
            .hdr
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|pixel| pixel[..6].iter().any(|&byte| byte != 0))
            .count()
            > 16,
        "必须真实绘制非零HDR RGB，不能把clear alpha当几何"
    );
}
pub(super) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
pub(super) fn shadow(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<u32> {
    assert!(renderer
        .scene
        .mesh
        .batches
        .iter()
        .any(|b| b.material.surface.alpha_mode == RenderAlphaMode::Mask && b.casts_shadow));
    super::super::geometry_paging::shadow_probe::read_with_coverage(renderer, context, label, true)
}
pub(super) fn status(renderer: &WgpuCanvasRenderer) -> serde_json::Value {
    let s = renderer.material_texture_encoding_status();
    serde_json::json!({"requested":format!("{:?}",s.requested),"accepted":format!("{:?}",s.accepted),
        "pending":s.pending,"last_error":s.last_error,"decisions":s.decisions})
}
