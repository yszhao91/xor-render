//! 原生产Context/主图/Shader和Shadow；不引入第二Queue或改生产资源权限。
pub(super) use super::super::scene_msaa::fixture::Capture;
use super::*;
pub(super) const EXTENT: [u32; 2] = [64, 64];
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    options: RuntimeRenderOptions,
) -> WgpuCanvasRenderer {
    let mut renderer =
        WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, options.renderer_config())
            .unwrap();
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.replace_assets(assets.clone());
    renderer.set_scene(scene);
    renderer
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
) -> Capture {
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "e56-static-uv0".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0, 0.0, 0.0, 1.0],
        view_camera: scene.camera.map(|camera| crate::canvas::RenderViewCamera {
            visibility_distance: Default::default(),
            camera,
            cut_revision: 0,
        }),
    };
    super::super::scene_msaa::fixture::encode(renderer, context, EXTENT, &[request], 1, true, true)
        .unwrap()
        .submit(context)
}
pub(super) fn equal(label: &str, a: &Capture, b: &Capture) {
    super::super::data_layers::fixture::equal(label, a, b);
    assert!(
        a.hdr
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|p| p[..6].iter().any(|&b| b != 0))
            .count()
            > 16,
        "必须实际覆盖非clear HDR"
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
        .any(|b| b.casts_shadow && b.material.surface.alpha_mode == RenderAlphaMode::Mask));
    super::super::geometry_paging::shadow_probe::read_with_coverage(renderer, context, label, true)
}
