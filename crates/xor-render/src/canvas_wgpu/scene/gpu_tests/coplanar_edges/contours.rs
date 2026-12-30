//! 真实CAD显示导出→原Surface FS；不改depth/bias，不用CPU生成附件。
use super::fixture::warm;
use super::*;
use crate::production::RenderPrimitiveBinding;
#[path = "contours/fixture.rs"]
mod fixture;
#[path = "contours/shared.rs"]
mod shared;

#[test]
#[ignore = "真实GPU：先CAD v2导出并绑定SHA；逐像素复核原R5相机49类GE拒绝与Surface内轮廓"]
fn actual_author_contours_shade_in_surface_and_remove_strict_depth_rejections_without_bias() {
    assert!(std::env::var_os("XOR_RENDER_EVIDENCE_DIR").is_some());
    let (data, fixture_sha) = fixture::load();
    let context = shared_surface::fixture::context(false);
    let validation = context
        .device()
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let mut renderer = WgpuCanvasRenderer::try_with_context(
        &context,
        FORMAT,
        1,
        interaction_frames::config("direct"),
    )
    .unwrap();
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    let request = RenderCanvasRequest {
        id: "actual-R5-contour-controlled64".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Cad,
        clear_color: [0.88, 0.89, 0.91, 1.],
        auxiliary_outputs: CanvasAuxiliaryOutputs::NONE,
        view_camera: Some(data.base.view_camera),
    };
    let mut scene = CanvasSceneSnapshot {
        camera: Some(data.base.view_camera.camera),
        ..Default::default()
    };
    renderer.set_scene(&scene);
    warm(&mut renderer, &context, &request, "contour-blank");
    let blank = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::Wireframe,
    );
    let asset = data.asset();
    let object = super::fixture::source_object(&data.base, asset.key.clone());
    scene.objects.push(object);
    renderer.set_assets(&RenderAssetSnapshot {
        meshes: vec![asset],
        ..Default::default()
    });
    renderer.set_scene(&scene);
    renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
    warm(&mut renderer, &context, &request, "contour-source");
    assert!(
        renderer.scene.pipelines.contours.prepared() != 0,
        "须真实装配Contour PSO，不能旧路线假过"
    );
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
    let measurement = probe::line_depth_pipeline(&renderer, context.device(), "fs_edge");
    // 两类正式边槽共用同一个原始线深度测量 PSO，保证每个被覆盖像素均能写出深度。
    let raw = std::mem::replace(&mut renderer.scene.pipelines.edges, measurement.clone());
    let original = std::mem::replace(&mut renderer.scene.pipelines.owner_edges, measurement);
    let measured = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::Wireframe,
    );
    renderer.scene.pipelines.edges = raw;
    renderer.scene.pipelines.owner_edges = original;
    let restored = probe::capture(
        &mut renderer,
        &context,
        &request,
        CanvasDisplayStyle::ShadedEdges,
    );
    let mut rejected = 0;
    let mut repaired = 0;
    let mut overlap = 0;
    for (name, capture) in [
        ("blank", &blank),
        ("surface", &surface),
        ("line", &line),
        ("combined", &combined),
        ("line-depth", &measured),
        ("restored", &restored),
    ] {
        fixture::assert_capture(capture);
        probe::save(&format!("contour-{name}"), capture);
    }
    assert_eq!(
        surface.depth, combined.depth,
        "同Surface颜色装饰不得变更任何主图depth字节"
    );
    assert_eq!(combined.hdr, restored.hdr);
    assert_eq!(combined.depth, restored.depth);
    assert!(surface.work.submitted_triangles > 0 && surface.work.submitted_lines == 0);
    assert_eq!(
        surface.work.submitted_triangles,
        combined.work.submitted_triangles
    );
    assert_eq!(
        combined.work.submitted_lines, 0,
        "认证Plane/Line的ShadedEdges不能又提交竞争深度的LineList"
    );
    assert!(line.work.submitted_lines > 0);
    let mut failures = Vec::new();
    for pixel in 0..64 * 64 {
        let depth = |capture: &probe::Capture| {
            f32::from_le_bytes(capture.depth[pixel * 4..pixel * 4 + 4].try_into().unwrap())
        };
        if fixture::color(&line, pixel) != fixture::color(&blank, pixel) && depth(&surface) > 0.0 {
            overlap += 1;
            assert!(depth(&measured) > 0.0, "线覆盖像素缺少原始线深度");
            if depth(&measured) < depth(&surface) {
                rejected += 1;
                if fixture::color(&combined, pixel) != fixture::color(&surface, pixel) {
                    repaired += 1;
                } else {
                    failures.push(pixel);
                }
            }
        }
    }
    assert!(
        overlap > 0 && rejected > 0,
        "须复现真正Line覆盖/GE拒绝，不能空输出通过"
    );
    assert_eq!(
        repaired, rejected,
        "所有真实Line覆盖而被Surface GE拒绝的像素须从原Surface内显示轮廓；缺失={failures:?}"
    );
    let report = serde_json::json!({"schema":"xor.author-contour-gpu/v1","fixture_sha256":fixture_sha,
        "source_sha256":data.base.source_sha256,"camera_sha256":data.base.camera_sha256,
        "controlled_physical_extent":[64,64],"surface_overlap":overlap,"legacy_ge_rejected":rejected,
        "surface_contour_repaired":repaired,"depth_bytes_identical":true,
        "draw_work":format!("{:?}",combined.work),"qualified_scope":"basic opaque/mask Plane+Line, MSAA1; no OS pixel replay"});
    super::super::image::save(
        "contour-result",
        "json",
        &serde_json::to_vec_pretty(&report).unwrap(),
    );
    assert!(pollster::block_on(validation.pop()).is_none());
}
