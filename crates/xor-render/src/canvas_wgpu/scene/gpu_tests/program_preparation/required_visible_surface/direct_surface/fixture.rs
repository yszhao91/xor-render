//! 薄装配只复用已验输入、真实Context/encode/submit/readback；不建立PSO/取消Owner。
use super::*;
pub(super) use scene_msaa::fixture::{Capture, Pending};
pub(super) const EXTENT: [u32; 2] = visible_fixture::EXTENT;

pub(super) fn source(slot: usize) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut source, assets) = visible_fixture::input();
    let mut object = source.objects[slot].clone();
    object.position = [0.; 3];
    object.scale = [if slot & 1 != 0 { -0.7 } else { 0.7 }, 0.7, 0.7];
    source.objects = vec![object];
    (source, assets)
}

pub(super) fn renderer(
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    samples: SceneMsaaMode,
    visible: bool,
    optional: u32,
    legacy: bool,
) -> WgpuCanvasRenderer {
    let mut config = visible_fixture::config(samples, optional);
    config.gpu_visibility = visible;
    let renderer = data_layers::fixture::renderer(ctx, source, assets, config);
    assert_eq!(renderer.scene.pipelines.visible.is_some(), visible);
    assert_eq!(
        renderer.scene.pipelines.environment_flavor == EnvironmentPipelineFlavor::LegacyModes,
        legacy
    );
    assert_eq!(renderer.scene.pipelines.surface.prepared_mask(), 0);
    assert!(renderer.scene.pipelines.surface.handles().is_empty());
    renderer
}

/// 真eager参考：任何M1前经唯一原工厂填同一Owner，绝不拿Visible开关冒充。
pub(super) fn fill_eager(renderer: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>, legacy: bool) {
    assert_eq!(renderer.diagnostics().frame_index, 0);
    let scene = &mut renderer.scene.pipelines;
    assert_eq!(scene.surface.prepared_mask(), 0);
    scene.surface = SurfacePipelines::new(
        ctx.device(),
        &scene.shader,
        &scene.scene_layout,
        false,
        legacy,
        scene.surface_sample_count(),
    );
    assert_eq!(scene.surface.prepared_mask(), 15);
    let actual = scene.surface.handles();
    assert_eq!(actual.len(), if legacy { 8 } else { 4 });
    for (index, handle) in actual.iter().enumerate() {
        assert!(!actual[..index].contains(handle));
    }
}

pub(super) fn views(profiles: &[RenderCanvasProfile]) -> Vec<RenderCanvasRequest> {
    profiles
        .iter()
        .enumerate()
        .map(|(index, &profile)| RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            view_camera: None,
            id: format!("direct-{index}"),
            profile,
            rect: PhysicalCanvasRect::new(index as u32 * 48, 0, 48, 64),
            clear_color: [0., 0., 0., 1.],
        })
        .collect()
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    profiles: &[RenderCanvasProfile],
    read_hdr: bool,
) -> Result<Pending, CanvasRenderError> {
    scene_msaa::fixture::encode(renderer, ctx, EXTENT, &views(profiles), 1, true, read_hdr)
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    profiles: &[RenderCanvasProfile],
) -> Capture {
    encode(renderer, ctx, profiles, true).unwrap().submit(ctx)
}
pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>) {
    crate::canvas_wgpu::scene::gpu_tests::program_preparation::fixture::settle(renderer, ctx);
}
pub(super) fn equal(label: &str, actual: &Capture, reference: &Capture) {
    visible_fixture::equal(label, actual, reference);
}
pub(super) fn save(
    label: &str,
    ctx: &Arc<GpuContext>,
    renderer: &WgpuCanvasRenderer,
    image: &Capture,
) {
    data_layers::fixture::save(label, renderer, image);
    f::json(
        &format!("{label}-source"),
        serde_json::json!({
            "schema":"xor-required-direct-consumer/1", "adapter":format!("{:?}",ctx.adapter().get_info()),
            "features":format!("{:?}",ctx.device().features()),"limits":format!("{:?}",ctx.device().limits()),
            "config":format!("{:?}",renderer.scene.config),"extent":EXTENT,"format":format!("{FORMAT:?}"),
            "sample_count":renderer.scene.pipelines.surface_sample_count(),
            "actual_mask":renderer.scene.pipelines.surface.prepared_mask(),
            "actual_distinct_handles":renderer.scene.pipelines.surface.handles().len(),
            "reference":"同Owner唯一原factory M1前真实全4/8；同Shader不是独立Shader oracle",
            "boundary":"实际RGBA/HDR和有限Owner，不是驱动全局编译/GPU时间/FPS",
        }),
    );
}
