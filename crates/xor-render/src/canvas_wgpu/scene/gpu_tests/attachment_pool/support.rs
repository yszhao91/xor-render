//! 复用原公开Context和生产编码夹具；不替换内部Texture，不持基线strong观察者。
pub(super) use super::super::scene_msaa::fixture::{context, Capture, Pending};
use super::*;

pub(super) fn config(limit: u64) -> ProductionRendererConfig {
    ProductionRendererConfig {
        scene_msaa: SceneMsaaMode::Disabled,
        target_budget_bytes: limit,
        gpu_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(super) fn scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::tangent_probe::fixture([1.0; 3], false, false, 1.0);
    scene.environment.mode = crate::canvas_scene::EnvironmentMode::Disabled;
    scene.objects[0].material.inline_surface.unlit = true;
    scene.objects[0].material.inline_surface.base_color = [1.0; 4];
    (scene, assets)
}
pub(super) fn renderer(context: &Arc<GpuContext>, limit: u64) -> WgpuCanvasRenderer {
    let mut renderer =
        WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config(limit)).unwrap();
    let (scene, assets) = scene();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    renderer
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    extent: [u32; 2],
    render: bool,
) -> Result<Pending, CanvasRenderError> {
    let request = RenderCanvasRequest {
        id: "附件池真实视图".into(),
        rect: PhysicalCanvasRect::new(0, 0, extent[0], extent[1]),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0, 0.0, 0.0, 1.0],
        view_camera: None,
        auxiliary_outputs: Default::default(),
    };
    super::super::scene_msaa::fixture::encode(
        renderer,
        context,
        extent,
        if render {
            std::slice::from_ref(&request)
        } else {
            &[]
        },
        1,
        true,
        render,
    )
}
pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) {
    drop(renderer.upload_pool.begin(context.device()).unwrap());
}
pub(super) fn assert_fresh(
    name: &str,
    actual: &Capture,
    context: &Arc<GpuContext>,
    extent: [u32; 2],
) {
    let mut fresh = renderer(context, u64::MAX);
    let expected = encode(&mut fresh, context, extent, true)
        .unwrap()
        .submit(context);
    super::super::image::save(name, "rgba", &actual.output);
    super::super::image::save(name, "rgba16f", &actual.hdr);
    super::super::image::save(&format!("{name}-fresh"), "rgba", &expected.output);
    super::super::image::save(&format!("{name}-fresh"), "rgba16f", &expected.hdr);
    assert_eq!(actual.output, expected.output, "池复用必须保持完整RGBA原件");
    assert_eq!(actual.hdr, expected.hdr, "池复用必须保持完整HDR原件");
    assert!(
        actual
            .hdr
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|p| p[..6].iter().any(|b| *b != 0))
            .count()
            > 16
    );
}
pub(super) fn save_facts(name: &str, renderer: &WgpuCanvasRenderer, facts: serde_json::Value) {
    let payload = serde_json::json!({"schema":"XOR_ATTACHMENT_POOL_GPU_V1", "facts":facts,
        "diagnostics":renderer.diagnostics(), "performance":"UNMEASURED"});
    super::super::image::save(name, "json", &serde_json::to_vec_pretty(&payload).unwrap());
}
