//! 正交相机、非均匀实例和公开Canvas入口的真实设备复核。
use super::*;
use crate::{canvas::RenderViewCamera, canvas_scene::CanvasProjection};
#[path = "variants/msaa.rs"]
mod msaa;
#[path = "variants/multi_plane.rs"]
mod multi_plane;
#[path = "variants/multiowner.rs"]
mod multiowner;
#[path = "variants/public_canvas.rs"]
mod public_canvas;

pub(super) fn validate_camera_and_transform_variants(
    renderer: &mut WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    input: &fixture::Input,
    asset_key: &str,
    fixture_sha: &str,
) {
    let mut orthographic = input.view_camera;
    orthographic.camera.projection = CanvasProjection::Orthographic {
        vertical_size: 5.8,
        near: 0.05,
        far: 5_000.0,
    };
    let cases = [
        (
            "perspective-nonuniform",
            input.view_camera,
            [1.35, 0.72, 1.0],
            PhysicalCanvasRect::new(0, 0, 64, 64),
            false,
        ),
        (
            "orthographic-nonuniform",
            orthographic,
            [0.72, 1.35, 1.0],
            PhysicalCanvasRect::new(0, 0, 64, 64),
            true,
        ),
        (
            "orthographic-cropped-nonuniform",
            orthographic,
            [0.72, 1.35, 1.0],
            PhysicalCanvasRect::new(9, 7, 46, 50),
            true,
        ),
    ];
    for (label, camera, scale, viewport, verify_public_route) in cases {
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
            &format!("coplanar-warm-blank-{label}"),
        );
        let blank = probe::capture(renderer, context, &request, CanvasDisplayStyle::Wireframe);
        let mut object = fixture::source_object(input, asset_key.to_owned());
        object.scale = scale;
        let source = CanvasSceneSnapshot {
            objects: vec![object],
            ..empty
        };
        renderer.set_scene(&source);
        renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
        fixture::warm(
            renderer,
            context,
            &request,
            &format!("coplanar-warm-{label}"),
        );
        let surface = probe::capture(renderer, context, &request, CanvasDisplayStyle::Shaded);
        let line = probe::capture(renderer, context, &request, CanvasDisplayStyle::Wireframe);
        let combined = probe::capture(renderer, context, &request, CanvasDisplayStyle::ShadedEdges);
        let baseline_pipeline = probe::line_depth_pipeline(renderer, context.device(), "fs_edge");
        let original =
            std::mem::replace(&mut renderer.scene.pipelines.owner_edges, baseline_pipeline);
        let baseline = probe::capture(renderer, context, &request, CanvasDisplayStyle::Wireframe);
        renderer.scene.pipelines.owner_edges =
            probe::line_depth_pipeline(renderer, context.device(), "fs_edge_owner");
        let owner_depth =
            probe::capture(renderer, context, &request, CanvasDisplayStyle::Wireframe);
        renderer.scene.pipelines.owner_edges = original;
        validate_depth_variant(
            label,
            &blank,
            &surface,
            &line,
            &combined,
            &baseline,
            &owner_depth,
            camera,
            scale,
            viewport,
            fixture_sha,
            "R5实际相机+原始02 CAD显示网格；受控64x64；非OS像素回放",
        );
        if verify_public_route {
            let _ = public_canvas::validate(renderer, context, &request, label);
        }
    }
    multiowner::validate(renderer, context, input, asset_key, fixture_sha);
    msaa::validate(context, input, asset_key);
}

fn request(camera: RenderViewCamera, rect: PhysicalCanvasRect) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "coplanar-edge-variant".into(),
        rect,
        profile: RenderCanvasProfile::Cad,
        clear_color: [0.88, 0.89, 0.91, 1.0],
        auxiliary_outputs: CanvasAuxiliaryOutputs::NONE,
        view_camera: Some(camera),
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_depth_variant(
    label: &str,
    blank: &probe::Capture,
    surface: &probe::Capture,
    line: &probe::Capture,
    combined: &probe::Capture,
    baseline: &probe::Capture,
    owner: &probe::Capture,
    camera: RenderViewCamera,
    scale: [f32; 3],
    viewport: PhysicalCanvasRect,
    fixture_sha: &str,
    scope: &str,
) {
    let mut line_pixels = 0;
    let mut on_surface = 0;
    let mut baseline_rejected = 0;
    let mut owner_rejected = 0;
    let mut owner_occluded_by_surface = 0;
    let mut mismatches = Vec::new();
    for pixel in 0..64 * 64 {
        let color = pixel * 8;
        let covered = line.hdr[color..color + 8] != blank.hdr[color..color + 8];
        let z_surface = depth(&surface.depth, pixel);
        let z_baseline = depth(&baseline.depth, pixel);
        let z_owner = depth(&owner.depth, pixel);
        let surface_covered = z_surface > 0.0;
        let owner_passes = covered && surface_covered && z_owner >= z_surface;
        let expected = if covered && (!surface_covered || owner_passes) {
            &line.hdr[color..color + 8]
        } else {
            &surface.hdr[color..color + 8]
        };
        if &combined.hdr[color..color + 8] != expected {
            mismatches.push(pixel);
        }
        if covered {
            line_pixels += 1;
            if surface_covered {
                on_surface += 1;
                baseline_rejected += if z_baseline < z_surface { 1 } else { 0 };
                if z_owner >= z_surface {
                    owner_rejected +=
                        if combined.hdr[color..color + 8] != line.hdr[color..color + 8] {
                            1
                        } else {
                            0
                        };
                } else {
                    owner_occluded_by_surface += 1;
                }
            }
        }
    }
    let report = serde_json::json!({
        "status": if line_pixels > 0 && on_surface > 0 && owner_rejected == 0 && mismatches.is_empty() { "passed" } else { "failed" },
        "case": label,
        "fixture_sha256": fixture_sha,
        "scope": scope,
        "camera": camera,
        "instance_scale": scale,
        "instance_scale_unit": "unitless",
        "viewport_rect": [viewport.x, viewport.y, viewport.width, viewport.height],
        "target_extent_pixels": [64, 64],
        "space_length_unit": "uu (1 uu = 1 cm)",
        "line_pixels": line_pixels,
        "line_pixels_on_surface": on_surface,
        "baseline_depth_rejected": baseline_rejected,
        "owner_depth_rejected": owner_rejected,
        "owner_edges_hidden_by_other_surface": owner_occluded_by_surface,
        "combined_color_mismatches": mismatches,
    });
    super::super::image::save(
        &format!("coplanar-{label}-classification"),
        "json",
        &serde_json::to_vec_pretty(&report).unwrap(),
    );
    assert!(
        line_pixels > 0 && on_surface > 0,
        "{label}: 空轮廓或没有落在表面上的线"
    );
    assert_eq!(owner_rejected, 0, "{label}: owner-plane深度仍丢失共面像素");
    assert!(
        mismatches.is_empty(),
        "{label}: Surface/edge组合着色不符合深度oracle"
    );
}

fn depth(bytes: &[u8], pixel: usize) -> f32 {
    f32::from_le_bytes(bytes[pixel * 4..pixel * 4 + 4].try_into().unwrap())
}
