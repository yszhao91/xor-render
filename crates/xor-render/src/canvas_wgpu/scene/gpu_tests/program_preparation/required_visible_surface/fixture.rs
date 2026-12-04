//! 只装配原 Context、输入和附件；场景与真实读回都由既有生产 fixture 承担。
use super::*;
pub(super) const EXTENT: [u32; 2] = [144, 64];

pub(super) fn context(legacy: bool) -> Arc<GpuContext> {
    let ctx =
        shared_surface::fixture::context_with_sampled_limit(false, if legacy { 8 } else { 29 });
    assert_ne!(ctx.adapter().get_info().device_type, wgpu::DeviceType::Cpu);
    ctx
}

pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = scene_msaa::fixture::triangle();
    let prototype = scene.objects[0].clone();
    scene.objects = (0..4)
        .map(|index| {
            let mut object = prototype.clone();
            object.id = format!("required-variant-{index}");
            object.position[0] += if index & 1 == 0 { -0.45 } else { 0.45 };
            object.position[1] += if index & 2 == 0 { -0.45 } else { 0.45 };
            object.scale = [0.4; 3];
            if index & 1 != 0 {
                object.scale[0] = -object.scale[0];
            }
            object.material.inline_surface.double_sided = index & 2 != 0;
            object.material.inline_surface.base_color = [0.2 + index as f32 * 0.2, 0.6, 0.3, 1.0];
            object.cast_shadows = false;
            object
        })
        .collect();
    (scene, assets)
}

pub(super) fn config(samples: SceneMsaaMode, optional: u32) -> ProductionRendererConfig {
    let mut config = scene_msaa::fixture::config(samples, u64::MAX);
    config.gpu_visibility = true;
    config.gpu_mesh_lod = false;
    config.gpu_multi_draw = false;
    config.scene_optional_pipeline_limit = optional;
    config
}

pub(super) fn renderer(
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    legacy: bool,
) -> WgpuCanvasRenderer {
    let renderer = data_layers::fixture::renderer(ctx, source, assets, config);
    assert!(
        renderer.scene.pipelines.visible.is_some(),
        "必须实际采用可见列表能力"
    );
    assert_eq!(
        renderer.scene.pipelines.environment_flavor == EnvironmentPipelineFlavor::LegacyModes,
        legacy
    );
    renderer
}

/// 独立 eager 参考仅经原 Visible 工厂填满四槽，不切换 GPU 能力或 Shader。
pub(super) fn fill_visible_eager(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    legacy: bool,
) {
    use crate::canvas_wgpu::scene::pipeline::raster::SurfacePipelines;
    let p = &mut renderer.scene.pipelines;
    let samples = p.surface_sample_count();
    let visible = p.visible.as_mut().expect("原 Visible 能力存在");
    visible.surface = Some(SurfacePipelines::new(
        ctx.device(),
        &p.shader,
        &visible.surface_layout,
        true,
        legacy,
        samples,
    ));
}

pub(super) fn views(mixed: bool) -> Vec<RenderCanvasRequest> {
    let profiles: &[RenderCanvasProfile] = if mixed {
        &[
            RenderCanvasProfile::Cad,
            RenderCanvasProfile::Scene3D,
            RenderCanvasProfile::Game,
        ]
    } else {
        &[RenderCanvasProfile::Cad]
    };
    profiles
        .iter()
        .enumerate()
        .map(|(index, &profile)| RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            view_camera: None,
            id: format!("required-view-{index}"),
            profile,
            rect: PhysicalCanvasRect::new(index as u32 * 48, 0, 48, 64),
            clear_color: [0.0, 0.0, 0.0, 1.0],
        })
        .collect()
}

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    mixed: bool,
) -> Result<scene_msaa::fixture::Pending, CanvasRenderError> {
    scene_msaa::fixture::encode(renderer, ctx, EXTENT, &views(mixed), 1, true, true)
}

pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    mixed: bool,
) -> scene_msaa::fixture::Capture {
    encode(renderer, ctx, mixed).unwrap().submit(ctx)
}

pub(super) fn equal(
    label: &str,
    a: &scene_msaa::fixture::Capture,
    b: &scene_msaa::fixture::Capture,
) {
    assert_eq!(a.output.len(), (EXTENT[0] * EXTENT[1] * 4) as usize);
    assert_eq!(a.hdr.len(), (EXTENT[0] * EXTENT[1] * 8) as usize);
    assert!(
        a.output
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[..3].iter().any(|&v| v > 0)),
        "不能只比较空黑图"
    );
    data_layers::fixture::equal(label, a, b);
}

/// Disabled环境下只核非CAD实际矩形内的HDR，不能借宿主附件清屏色证明物体可见。
pub(super) fn non_cad_surface(image: &scene_msaa::fixture::Capture) {
    assert!(
        image
            .hdr
            .as_chunks::<8>()
            .0
            .iter()
            .enumerate()
            .any(|(index, p)| {
                index % EXTENT[0] as usize >= 48
                    && p[..6]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .any(|word| u16::from_le_bytes(*word) & 0x7fff != 0)
            }),
        "非CAD真实view必须有非零作者表面HDR，不能只借宿主背景"
    );
}

pub(super) fn save(
    label: &str,
    ctx: &Arc<GpuContext>,
    renderer: &WgpuCanvasRenderer,
    image: &scene_msaa::fixture::Capture,
) {
    data_layers::fixture::save(label, renderer, image);
    f::json(
        &format!("{label}-source"),
        serde_json::json!({
            "schema":"xor-required-visible-consumer/1", "adapter":format!("{:?}", ctx.adapter().get_info()),
            "features":format!("{:?}", ctx.device().features()), "limits":format!("{:?}", ctx.device().limits()),
            "config":format!("{:?}", renderer.scene.config), "output_format":format!("{FORMAT:?}"),
            "extent":EXTENT, "output_sample_count":1,
            "source":"原 scene_msaa triangle、真实原 frame encode/submit/texture readback",
            "boundary":"本Owner实际factory/发布及RGBA/HDR，不是驱动纯PSO编译或FPS"
        }),
    );
}
