//! 原闭合Context和正常生产入口；不强制cap3，不直接调用资源工厂。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;
const EXTENT: [u32; 2] = [97, 65];
pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: true,
        gpu_mesh_lod: true,
        gpu_multi_draw: true,
        gpu_spatial_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        geometry_page_bytes: 8192,
        mesh_lod_screen_error_pixels: 0.5,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(super) fn renderer(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    io::renderer(ctx, scene, assets, config)
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    render: bool,
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let requests = [RenderCanvasRequest {
        id: "e70-ordinary-textures".into(),
        profile: RenderCanvasProfile::Game,
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        view_camera: None,
        auxiliary_outputs: Default::default(),
        clear_color: [0., 0., 0., 1.],
    }];
    super::super::scene_msaa::fixture::encode(
        renderer,
        ctx,
        EXTENT,
        if render { &requests } else { &[] },
        1,
        true,
        render,
    )
}
pub(super) fn draw(renderer: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>) -> Capture {
    encode(renderer, ctx, true).unwrap().submit(ctx)
}
pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>) {
    drop(renderer.upload_pool.begin(ctx.device()).unwrap());
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
}
pub(super) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
pub(super) fn reference(
    renderer: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    capture: &Capture,
    label: &str,
) {
    let mut fresh = self::renderer(ctx, scene, assets, config());
    io::equal(label, capture, &draw(&mut fresh, ctx));
    io::save(label, renderer, capture);
}
pub(super) fn no_geometry_upload(renderer: &WgpuCanvasRenderer, pure: bool) {
    let d = renderer.diagnostics();
    assert!(!d.scene_mesh_rebuilt && !d.scene_bounds_rebuilt && !d.spatial.tree_rebuilt);
    assert_eq!(
        d.uploaded_vertex_bytes + d.uploaded_index_bytes + d.uploaded_bounds_bytes,
        0
    );
    if pure {
        assert_eq!(
            d.uploaded_instance_bytes + d.uploaded_material_parameter_bytes,
            0
        );
        assert_eq!(d.local_lighting.uploaded_light_bytes, 0);
    }
}
