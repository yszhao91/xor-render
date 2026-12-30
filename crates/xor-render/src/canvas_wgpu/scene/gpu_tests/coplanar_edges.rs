//! 固定真实02原显示网格/R5实际相机的图元采样诊断；不判定产品已修复。
use super::*;
use crate::canvas::CanvasAuxiliaryOutputs;
use crate::production::RenderAssetSnapshot;
#[path = "coplanar_edges/contours.rs"]
mod contours;
#[path = "coplanar_edges/evidence.rs"]
mod evidence;
#[path = "coplanar_edges/fixture.rs"]
mod fixture;
#[path = "coplanar_edges/probe.rs"]
mod probe;
#[path = "coplanar_edges/variants.rs"]
mod variants;

#[test]
#[ignore = "真实GPU诊断：先执行CAD导出，缺文件/设备/证据目录明确失败；不代表产品级CAD修复"]
fn actual_coplanar_surface_edges_recover_roundoff_and_preserve_occlusion() {
    assert!(
        std::env::var_os("XOR_RENDER_EVIDENCE_DIR").is_some(),
        "须独占证据目录"
    );
    let (input, fixture_sha) = fixture::load();
    let context = shared_surface::fixture::context(false);
    let validation = context
        .device()
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let config = interaction_frames::config("direct");
    let mut renderer = WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    let request = RenderCanvasRequest {
        id: "actual-R5-camera-controlled-64".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Cad,
        clear_color: [0.88, 0.89, 0.91, 1.],
        auxiliary_outputs: CanvasAuxiliaryOutputs::NONE,
        view_camera: Some(input.view_camera),
    };
    let empty = CanvasSceneSnapshot {
        camera: Some(input.view_camera.camera),
        ..Default::default()
    };
    renderer.set_scene(&empty);
    fixture::warm(&mut renderer, &context, &request, "coplanar-warm-blank");
    let blank = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::Wireframe,
    );
    assert_eq!(blank.hdr.len(), 64 * 64 * 8);
    let (asset, occluder_asset, occluder_asset_key) = fixture::assets(&input);
    let object = fixture::source_object(&input, asset.key.clone());
    let source = CanvasSceneSnapshot {
        objects: vec![object],
        ..empty
    };
    renderer.set_assets(&RenderAssetSnapshot {
        meshes: vec![asset, occluder_asset],
        ..Default::default()
    });
    renderer.set_scene(&source);
    renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
    fixture::warm(&mut renderer, &context, &request, "coplanar-warm-source");
    let surface = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::Shaded,
    );
    let line = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::Wireframe,
    );
    let combined = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::ShadedEdges,
    );
    let baseline_pipeline = probe::line_depth_pipeline(&renderer, context.device(), "fs_edge");
    let original = std::mem::replace(&mut renderer.scene.pipelines.owner_edges, baseline_pipeline);
    let baseline = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::Wireframe,
    );
    let owner_pipeline = probe::line_depth_pipeline(&renderer, context.device(), "fs_edge_owner");
    renderer.scene.pipelines.owner_edges = owner_pipeline;
    let owner_depth = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::Wireframe,
    );
    renderer.scene.pipelines.owner_edges = original;
    let unchanged = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::ShadedEdges,
    );
    let scale_toward_camera = 0.9999;
    let (occluder, camera_axis_separation_uu) =
        fixture::occluder_object(&input, occluder_asset_key, scale_toward_camera);
    let mut occlusion_scene = source.clone();
    occlusion_scene.objects.push(occluder);
    renderer.set_scene(&occlusion_scene);
    fixture::warm(
        &mut renderer,
        &context,
        &request,
        "coplanar-warm-occlusion-control",
    );
    let occlusion_surface = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::Shaded,
    );
    let occlusion_combined = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::ShadedEdges,
    );
    evidence::validate_captures([
        ("blank", &blank),
        ("surface", &surface),
        ("line", &line),
        ("combined", &combined),
        ("baseline-line-depth", &baseline),
        ("owner-plane-depth", &owner_depth),
        ("combined-restored", &unchanged),
        ("occlusion-surface", &occlusion_surface),
        ("occlusion-combined", &occlusion_combined),
    ]);
    assert!(surface.work.submitted_triangles > 0 && surface.work.submitted_lines == 0);
    assert!(
        line.work.submitted_lines > 0 && line.work.submitted_triangles == 1,
        "原Cad背景全屏三角之外不能画面"
    );
    assert!(combined.work.submitted_triangles > 1 && combined.work.submitted_lines > 0);
    assert_eq!(combined.hdr, unchanged.hdr, "测量PSO必须恢复，原C不被修改");
    assert_eq!(combined.depth, surface.depth, "生产轮廓线须不写Main depth");
    assert_eq!(
        occlusion_combined.depth, occlusion_surface.depth,
        "被遮挡轮廓线须不写Main depth"
    );
    assert!(occlusion_combined.work.submitted_lines > 0);
    assert_eq!(
        line.hdr, baseline.hdr,
        "仅测量write开关不得改变线覆盖或色彩"
    );
    assert_eq!(
        line.hdr, owner_depth.hdr,
        "owner平面深度不能改变线颜色或覆盖"
    );
    assert!(line
        .depth
        .as_chunks::<4>()
        .0
        .iter()
        .all(|b| f32::from_le_bytes(*b) == 0.));
    let views = super::view_plan::resolve(&renderer, std::slice::from_ref(&request), [64, 64]);
    evidence::classify_depths(evidence::DepthInputs {
        blank: &blank,
        surface: &surface,
        line: &line,
        combined: &combined,
        baseline: &baseline,
        owner_depth: &owner_depth,
        occlusion_surface: &occlusion_surface,
        occlusion_combined: &occlusion_combined,
        input: &input,
        fixture_sha: &fixture_sha,
        raster_view_projection: crate::canvas_wgpu::scene::view_params::columns(
            views.views()[0].raster_camera().view_projection(),
        ),
        occlusion_radial_scale: scale_toward_camera,
        occlusion_camera_axis_separation_uu: camera_axis_separation_uu,
    });
    assert!(pollster::block_on(validation.pop()).is_none());
}

#[test]
#[ignore = "真实 GPU 专项：正交/非均匀实例与公开Canvas/AOV边界验收"]
fn actual_coplanar_surface_edges_support_view_variants_and_multiple_owners() {
    assert!(
        std::env::var_os("XOR_RENDER_EVIDENCE_DIR").is_some(),
        "须独占证据目录"
    );
    let (input, fixture_sha) = fixture::load();
    let context = shared_surface::fixture::context(false);
    let validation = context
        .device()
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let config = interaction_frames::config("direct");
    let mut renderer = WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    let (asset, _, _) = fixture::assets(&input);
    let asset_key = asset.key.clone();
    renderer.set_assets(&RenderAssetSnapshot {
        meshes: vec![asset],
        ..Default::default()
    });
    variants::validate_camera_and_transform_variants(
        &mut renderer,
        &context,
        &input,
        &asset_key,
        &fixture_sha,
    );
    assert!(pollster::block_on(validation.pop()).is_none());
}
