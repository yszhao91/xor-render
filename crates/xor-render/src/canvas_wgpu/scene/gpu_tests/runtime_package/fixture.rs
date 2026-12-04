//! 同一closed Context两套production renderer；没有参考shader或第二Queue。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;
pub(super) const EXTENT: [u32; 2] = [97, 65];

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
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
) -> Pending {
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "e53-runtime-camera".into(),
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
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
) -> Capture {
    encode(renderer, context, scene).submit(context)
}
pub(super) fn equal(label: &str, actual: &Capture, source: &Capture) {
    super::super::data_layers::fixture::equal(label, actual, source);
    assert!(
        actual
            .hdr
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|pixel| pixel[..6].iter().any(|&byte| byte != 0))
            .count()
            > 16,
        "包消费者必须绘制真实非零HDR几何"
    );
}
pub(super) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
