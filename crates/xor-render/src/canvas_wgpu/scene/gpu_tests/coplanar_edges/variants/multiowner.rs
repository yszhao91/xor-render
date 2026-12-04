//! 两个独立Surface实例沿同一作者平面发生部分重叠时的深度归属。
use super::*;

pub(super) fn validate(
    renderer: &mut WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    input: &fixture::Input,
    asset_key: &str,
    fixture_sha: &str,
) {
    renderer.set_interaction_highlights(true);
    let mut camera = input.view_camera;
    camera.camera.projection = CanvasProjection::Orthographic {
        vertical_size: 5.8,
        near: 0.05,
        far: 5_000.0,
    };
    let viewport = PhysicalCanvasRect::new(0, 0, 64, 64);
    let request = request(camera, viewport);
    let empty = CanvasSceneSnapshot {
        camera: Some(camera.camera),
        ..Default::default()
    };
    renderer.set_scene(&empty);
    fixture::warm(
        renderer,
        context,
        &request,
        "coplanar-warm-multiowner-blank",
    );
    let blank = probe::capture(renderer, context, &request, CanvasDisplayStyle::Wireframe);

    let mut first = fixture::source_object(input, asset_key.to_owned());
    first.scale = [1.35, 0.72, 1.0];
    first.selected = true;
    let mut second = fixture::source_object(input, asset_key.to_owned());
    second.id = format!("{}-coplanar-instance-b", input.entity_id);
    second.position = [0.55, -0.03, 0.03];
    second.rotation_degrees[2] = 7.0;
    second.scale = [0.85, 1.10, 1.0];
    second.hovered = true;
    let source = CanvasSceneSnapshot {
        objects: vec![first.clone(), second.clone()],
        ..empty
    };
    renderer.set_scene(&source);
    renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
    fixture::warm(renderer, context, &request, "coplanar-warm-multiowner");
    let surface = probe::capture(renderer, context, &request, CanvasDisplayStyle::Shaded);
    let line = probe::capture(renderer, context, &request, CanvasDisplayStyle::Wireframe);
    let combined = probe::capture(renderer, context, &request, CanvasDisplayStyle::ShadedEdges);
    let baseline_pipeline = probe::line_depth_pipeline(renderer, context.device(), "fs_edge");
    let original = std::mem::replace(&mut renderer.scene.pipelines.owner_edges, baseline_pipeline);
    let baseline = probe::capture(renderer, context, &request, CanvasDisplayStyle::Wireframe);
    renderer.scene.pipelines.owner_edges =
        probe::line_depth_pipeline(renderer, context.device(), "fs_edge_owner");
    let owner_depth = probe::capture(renderer, context, &request, CanvasDisplayStyle::Wireframe);
    renderer.scene.pipelines.owner_edges = original;
    validate_depth_variant(
        "orthographic-multiowner-overlap",
        &blank,
        &surface,
        &line,
        &combined,
        &baseline,
        &owner_depth,
        camera,
        first.scale,
        viewport,
        fixture_sha,
        "R5实际相机+原始02 CAD显示网格双实例；受控64x64；非OS像素回放",
    );
    let distinct_ids = public_canvas::validate_interaction_highlights(
        renderer,
        context,
        &request,
        &source,
        "orthographic-multiowner-overlap",
        2,
    );
    assert_eq!(distinct_ids.len(), 2, "两个重叠实例都须保留独立Object ID");
}
