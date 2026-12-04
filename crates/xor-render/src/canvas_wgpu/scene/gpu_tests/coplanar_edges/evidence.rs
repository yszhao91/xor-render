//! 比较冻结附件并生成可复核的逐像素深度/遮挡记录。
use super::fixture::Input;
use super::probe::{self, Capture};

pub(super) fn validate_captures<const N: usize>(captures: [(&str, &Capture); N]) {
    for (name, capture) in captures {
        probe::save(&format!("coplanar-{name}"), capture);
        assert_eq!(capture.hdr.len(), 64 * 64 * 8);
        assert_eq!(capture.depth.len(), 64 * 64 * 4);
        assert!(
            capture
                .hdr
                .as_chunks::<2>()
                .0
                .iter()
                .all(|bits| u16::from_le_bytes(*bits) & 0x7c00 != 0x7c00),
            "HDR不能用NaN/Inf通过颜色判据"
        );
        assert!(
            capture
                .depth
                .as_chunks::<4>()
                .0
                .iter()
                .all(|bits| f32::from_le_bytes(*bits).is_finite()),
            "深度附件必须全部有限"
        );
    }
}

pub(super) struct DepthInputs<'a> {
    pub blank: &'a Capture,
    pub surface: &'a Capture,
    pub line: &'a Capture,
    pub combined: &'a Capture,
    pub baseline: &'a Capture,
    pub owner_depth: &'a Capture,
    pub occlusion_surface: &'a Capture,
    pub occlusion_combined: &'a Capture,
    pub input: &'a Input,
    pub fixture_sha: &'a str,
    pub raster_view_projection: [[f32; 4]; 4],
    pub occlusion_radial_scale: f32,
    pub occlusion_camera_axis_separation_uu: f32,
}

pub(super) fn classify_depths(inputs: DepthInputs<'_>) {
    let DepthInputs {
        blank,
        surface,
        line,
        combined,
        baseline,
        owner_depth,
        occlusion_surface,
        occlusion_combined,
        input,
        fixture_sha,
        raster_view_projection,
        occlusion_radial_scale,
        occlusion_camera_axis_separation_uu,
    } = inputs;
    let mut covered = 0;
    let mut on_surface = 0;
    let mut baseline_rejected = 0;
    let mut baseline_accepted = 0;
    let mut owner_rejected = 0;
    let mut owner_accepted = 0;
    let mut mismatches = Vec::new();
    let mut pixels = Vec::new();
    for pixel in 0..64 * 64 {
        let color_at = pixel * 8;
        if line.hdr[color_at..color_at + 8] == blank.hdr[color_at..color_at + 8] {
            if combined.hdr[color_at..color_at + 8] != surface.hdr[color_at..color_at + 8] {
                mismatches.push(pixel);
            }
            assert_eq!(
                &baseline.depth[pixel * 4..pixel * 4 + 4],
                &[0; 4],
                "无覆盖像素不能产生测量深度"
            );
            assert_eq!(
                &owner_depth.depth[pixel * 4..pixel * 4 + 4],
                &[0; 4],
                "无覆盖像素不能产生owner深度"
            );
            continue;
        }
        covered += 1;
        let depth_at = pixel * 4;
        let z_surface = read_depth(&surface.depth, depth_at);
        let z_baseline = read_depth(&baseline.depth, depth_at);
        let z_owner = read_depth(&owner_depth.depth, depth_at);
        assert!(z_surface.is_finite() && z_baseline.is_finite() && z_owner.is_finite());
        assert!(z_baseline > 0. && z_owner > 0.);
        let baseline_passes = z_baseline >= z_surface;
        let owner_passes = z_owner >= z_surface;
        if z_surface > 0. {
            on_surface += 1;
            if baseline_passes {
                baseline_accepted += 1;
            } else {
                baseline_rejected += 1;
            }
            if owner_passes {
                owner_accepted += 1;
            } else {
                owner_rejected += 1;
            }
        }
        let expected = if owner_passes {
            &line.hdr[color_at..color_at + 8]
        } else {
            &surface.hdr[color_at..color_at + 8]
        };
        if &combined.hdr[color_at..color_at + 8] != expected {
            mismatches.push(pixel);
        }
        pixels.push(serde_json::json!({
            "pixel": [pixel % 64, pixel / 64],
            "surface_depth_bits": z_surface.to_bits(),
            "baseline_line_depth_bits": z_baseline.to_bits(),
            "owner_plane_depth_bits": z_owner.to_bits(),
            "baseline_ge_passes": baseline_passes,
            "owner_ge_passes": owner_passes,
            "actual_matches_owner_prediction": &combined.hdr[color_at..color_at + 8] == expected,
        }));
    }
    let (occlusion_line_pixels, occlusion_depth_order_failures, occlusion_pixel_mismatches) =
        measure_occlusion(
            blank,
            line,
            surface,
            owner_depth,
            occlusion_surface,
            occlusion_combined,
        );
    let status = if !mismatches.is_empty() {
        "oracle_mismatch"
    } else if covered == 0 || on_surface == 0 {
        "empty_probe"
    } else if owner_rejected > 0 || occlusion_pixel_mismatches > 0 {
        "owner_depth_loss_remains"
    } else {
        "owner_plane_depth_recovers_coverage_and_preserves_occlusion"
    };
    let report = serde_json::json!({
        "status": status,
        "fixture_sha256": fixture_sha,
        "source_sha256": input.source_sha256,
        "camera_sha256": input.camera_sha256,
        "camera": input.view_camera,
        "scope": "R5 actual camera + original02 CAD display mesh; controlled64x64; not OS pixel replay",
        "sample_count": 1,
        "controlled_unlit_color": true,
        "copied_source_entity": input.entity_id,
        "raster_view_projection": raster_view_projection,
        "covered": covered,
        "covered_on_surface": on_surface,
        "baseline_rejected_by_depth": baseline_rejected,
        "baseline_accepted_by_depth": baseline_accepted,
        "owner_rejected_by_depth": owner_rejected,
        "owner_accepted_by_depth": owner_accepted,
        "owner_relative_reverse_z_rounding_margin": 3.0517578125e-5,
        "occlusion_radial_scale": occlusion_radial_scale,
        "occlusion_camera_axis_separation_uu": occlusion_camera_axis_separation_uu,
        "owner_line_pixels_under_occluder": occlusion_line_pixels,
        "occlusion_depth_order_failures": occlusion_depth_order_failures,
        "occlusion_pixel_mismatches": occlusion_pixel_mismatches,
        "mismatches": mismatches,
        "pixels": pixels,
    });
    super::super::image::save(
        "coplanar-classification",
        "json",
        &serde_json::to_vec_pretty(&report).unwrap(),
    );
    assert!(covered > 0 && on_surface > 0, "不能用空线/空面通过诊断");
    assert!(
        baseline_rejected > 0,
        "原线深度损失必须在同次真实GPU运行中复现"
    );
    assert_eq!(owner_rejected, 0, "像素中心owner平面深度仍有丢线");
    assert_eq!(
        occlusion_line_pixels, on_surface,
        "受控前景面必须遮住每个落在owner Surface上的线像素"
    );
    assert_eq!(
        occlusion_pixel_mismatches, 0,
        "owner平面余量错误通过前方不共面的遮挡体"
    );
    assert_eq!(
        occlusion_depth_order_failures, 0,
        "owner线深度不得到达前方遮挡面"
    );
    assert!(
        report["mismatches"].as_array().unwrap().is_empty(),
        "覆盖/比较之外还有因素；保原始附件，不把异常归深度竞争"
    );
}

fn measure_occlusion(
    blank: &Capture,
    line: &Capture,
    surface: &Capture,
    owner_depth: &Capture,
    occlusion_surface: &Capture,
    occlusion_combined: &Capture,
) -> (usize, usize, usize) {
    let mut line_pixels = 0;
    let mut depth_order_failures = 0;
    let mut color_mismatches = 0;
    for pixel in 0..64 * 64 {
        let color_at = pixel * 8;
        if line.hdr[color_at..color_at + 8] == blank.hdr[color_at..color_at + 8] {
            continue;
        }
        let source_surface_depth = read_depth(&surface.depth, pixel * 4);
        let occlusion_surface_depth = read_depth(&occlusion_surface.depth, pixel * 4);
        if source_surface_depth <= 0.0 || occlusion_surface_depth <= source_surface_depth {
            continue;
        }
        line_pixels += 1;
        let edge_depth = read_depth(&owner_depth.depth, pixel * 4);
        if edge_depth >= occlusion_surface_depth {
            depth_order_failures += 1;
        }
        if occlusion_surface.hdr[color_at..color_at + 8]
            != occlusion_combined.hdr[color_at..color_at + 8]
        {
            color_mismatches += 1;
        }
    }
    (line_pixels, depth_order_failures, color_mismatches)
}

fn read_depth(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
