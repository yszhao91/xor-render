//! 同一实际Context/生产主图；独立相机消费作者投影，未替换生产Shader。
pub(super) use super::super::scene_msaa::fixture::Capture;
use super::*;
use crate::canvas::RenderViewCamera;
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
        id: "e55-mip-quality".into(),
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0, 0.0, 0.0, 1.0],
        view_camera: scene.camera.map(|camera| RenderViewCamera {
            visibility_distance: Default::default(),
            camera,
            cut_revision: 0,
        }),
    };
    super::super::scene_msaa::fixture::encode(renderer, context, EXTENT, &[request], 1, true, true)
        .unwrap()
        .submit(context)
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
        "必须真实绘制HDR RGB，不能以全clear当颜色/法线正确"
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
        .any(|batch| batch.casts_shadow
            && batch.material.surface.alpha_mode == RenderAlphaMode::Mask));
    super::super::geometry_paging::shadow_probe::read_with_coverage(renderer, context, label, true)
}
