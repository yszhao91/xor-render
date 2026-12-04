//! 平面零核与CAD保持原图；合法Attributes与4×沿同一个几何过滤入口。
use super::*;
pub(super) fn verify(context: &Arc<GpuContext>) {
    for (flat, profile, label) in [
        (true, RenderCanvasProfile::Game, "flat"),
        (false, RenderCanvasProfile::Cad, "cad"),
    ] {
        let (scene, assets) = fixture::scene_assets(flat, 0.);
        let request = fixture::request(EXTENT, profile);
        let mut disabled = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::Disabled,
            SceneMsaaMode::Disabled,
        );
        let mut geometric = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::Geometric,
            SceneMsaaMode::Disabled,
        );
        let a = capture::draw(
            &mut disabled,
            context,
            &request,
            &format!("e70-{label}-disabled"),
        );
        let b = capture::draw(
            &mut geometric,
            context,
            &request,
            &format!("e70-{label}-geometric"),
        );
        capture::equal(&a, &b);
    }
}
pub(super) fn attributes(context: &Arc<GpuContext>) {
    assert_eq!(
        context
            .device()
            .limits()
            .max_storage_buffers_per_shader_stage,
        0
    );
    let (mut scene, assets) = fixture::scene_assets(false, 0.);
    scene.objects[0].material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    let mut renderer = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Geometric,
        SceneMsaaMode::Msaa4x,
    );
    let frame = capture::draw(
        &mut renderer,
        context,
        &fixture::request(EXTENT, RenderCanvasProfile::Game),
        "e70-attributes-mask-msaa4",
    );
    oracle::roughness(&frame, 0.);
    // 合法signed/zero normal.scale输入未改变；本过滤不读取或限制这个作者字段。
    json(
        "e70-attributes-facts",
        serde_json::json!({"limits":format!("{:?}",context.device().limits()),
        "scene_samples":4,"diagnostics":renderer.diagnostics()}),
    );
}
