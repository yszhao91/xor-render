//! 在真实GPU上独立验证同一Surface子网格内的两个正交平面边。
use super::*;
use crate::canvas_scene::CanvasProjection;
use crate::production::RenderAssetSnapshot;

struct DepthCaptures {
    surface: probe::Capture,
    line: probe::Capture,
    combined: probe::Capture,
    baseline: probe::Capture,
    owner_depth: probe::Capture,
}

#[test]
#[ignore = "真实GPU专项：同一CAD Surface子网格内正交面owner深度"]
fn actual_gpu_owner_edges_support_two_orthogonal_faces_in_one_submesh() {
    assert!(
        std::env::var_os("XOR_RENDER_EVIDENCE_DIR").is_some(),
        "须独占证据目录"
    );
    let (source_input, _) = fixture::load();
    let (input, geometry_sha) = fixture::with_orthogonal_surfaces(source_input);
    let mut camera = input.view_camera;
    camera.camera.projection = CanvasProjection::Orthographic {
        vertical_size: 5.8,
        near: 0.05,
        far: 5_000.0,
    };
    let viewport = PhysicalCanvasRect::new(0, 0, 64, 64);
    let render_request = request(camera, viewport);
    let context = shared_surface::fixture::context(false);
    let validation = context
        .device()
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let config = interaction_frames::config("direct");
    let mut renderer = WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    let empty = CanvasSceneSnapshot {
        camera: Some(camera.camera),
        ..Default::default()
    };
    renderer.set_scene(&empty);
    fixture::warm(
        &mut renderer,
        &context,
        &render_request,
        "orthogonal-owner-warm-blank",
    );
    let blank = probe::capture(
        &mut renderer,
        &context,
        &render_request,
        CanvasDisplayStyle::Wireframe,
    );

    let (asset, _, _) = fixture::assets(&input);
    assert_eq!(asset.submeshes.len(), 1, "正交面须保持在一个Surface子网格");
    let object = fixture::source_object(&input, asset.key.clone());
    let source = CanvasSceneSnapshot {
        objects: vec![object],
        ..empty.clone()
    };
    let combined = captures(
        &mut renderer,
        &context,
        &render_request,
        asset.clone(),
        &source,
        "combined",
    );
    validate_depth_variant(
        "orthogonal-two-face-one-submesh",
        &blank,
        &combined.surface,
        &combined.line,
        &combined.combined,
        &combined.baseline,
        &combined.owner_depth,
        camera,
        [1.0; 3],
        viewport,
        &geometry_sha,
        "synthetic orthogonal CAD planes + frozen R5 camera; controlled64x64; not OS pixel replay",
    );

    let face_edges = [
        ("horizontal", [0, 1, 2, 0, 2, 3], [0, 1, 1, 2, 2, 3, 3, 0]),
        ("vertical", [4, 5, 6, 4, 6, 7], [4, 5, 5, 6, 6, 7, 7, 4]),
    ];
    let mut face_reports = Vec::new();
    for (label, indices, edges) in face_edges {
        let mut face_asset = asset.clone();
        face_asset.key = format!("{}-{label}", asset.key);
        face_asset.indices = std::sync::Arc::<[u32]>::from(indices.as_slice());
        face_asset.submeshes[0].index_count = indices.len() as u32;
        face_asset.submeshes[0].edge_indices =
            Some(std::sync::Arc::<[u32]>::from(edges.as_slice()));
        let face_object = fixture::source_object(&input, face_asset.key.clone());
        let face_scene = CanvasSceneSnapshot {
            objects: vec![face_object],
            ..empty.clone()
        };
        let captures = captures(
            &mut renderer,
            &context,
            &render_request,
            face_asset,
            &face_scene,
            label,
        );
        let (line_pixels, on_surface, owner_rejected) = classify_face_edges(
            &blank,
            &captures.surface,
            &captures.line,
            &captures.owner_depth,
        );
        assert!(
            line_pixels > 0 && on_surface > 0,
            "{label}平面的边线必须有真实GPU覆盖"
        );
        assert_eq!(owner_rejected, 0, "{label}平面的owner深度不能丢失落面线");
        face_reports.push(serde_json::json!({
            "plane": label,
            "line_pixels": line_pixels,
            "line_pixels_on_surface": on_surface,
            "owner_depth_rejected": owner_rejected,
        }));
    }
    super::super::super::image::save(
        "orthogonal-two-face-owner-classification",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "status": "passed",
            "geometry_sha256": geometry_sha,
            "faces_in_one_surface_submesh": 2,
            "face_reports": face_reports,
        }))
        .unwrap(),
    );
    assert!(pollster::block_on(validation.pop()).is_none());
}

fn captures(
    renderer: &mut WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    request: &RenderCanvasRequest,
    asset: crate::production::RenderMeshAsset,
    source: &CanvasSceneSnapshot,
    label: &str,
) -> DepthCaptures {
    renderer.set_assets(&RenderAssetSnapshot {
        meshes: vec![asset],
        ..Default::default()
    });
    renderer.set_scene(source);
    renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
    fixture::warm(
        renderer,
        context,
        request,
        &format!("orthogonal-owner-warm-{label}"),
    );
    let surface = probe::capture(renderer, context, request, CanvasDisplayStyle::Shaded);
    let line = probe::capture(renderer, context, request, CanvasDisplayStyle::Wireframe);
    let combined = probe::capture(renderer, context, request, CanvasDisplayStyle::ShadedEdges);
    let baseline_pipeline = probe::line_depth_pipeline(renderer, context.device(), "fs_edge");
    let original = std::mem::replace(&mut renderer.scene.pipelines.owner_edges, baseline_pipeline);
    let baseline = probe::capture(renderer, context, request, CanvasDisplayStyle::Wireframe);
    renderer.scene.pipelines.owner_edges =
        probe::line_depth_pipeline(renderer, context.device(), "fs_edge_owner");
    let owner_depth = probe::capture(renderer, context, request, CanvasDisplayStyle::Wireframe);
    renderer.scene.pipelines.owner_edges = original;
    DepthCaptures {
        surface,
        line,
        combined,
        baseline,
        owner_depth,
    }
}

fn classify_face_edges(
    blank: &probe::Capture,
    surface: &probe::Capture,
    line: &probe::Capture,
    owner_depth: &probe::Capture,
) -> (usize, usize, usize) {
    let mut line_pixels = 0;
    let mut on_surface = 0;
    let mut owner_rejected = 0;
    for pixel in 0..64 * 64 {
        let color = pixel * 8;
        if line.hdr[color..color + 8] == blank.hdr[color..color + 8] {
            continue;
        }
        line_pixels += 1;
        if depth(&surface.depth, pixel) > 0.0 {
            on_surface += 1;
            if depth(&owner_depth.depth, pixel) < depth(&surface.depth, pixel) {
                owner_rejected += 1;
            }
        }
    }
    (line_pixels, on_surface, owner_rejected)
}

fn depth(bytes: &[u8], pixel: usize) -> f32 {
    f32::from_le_bytes(bytes[pixel * 4..pixel * 4 + 4].try_into().unwrap())
}
