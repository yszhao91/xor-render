//! 真实4×场景MSAA下的CAD owner边线与交互输出。
use super::*;
use crate::production::{RenderAssetSnapshot, SceneMsaaMode};

pub(super) fn validate(
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    input: &fixture::Input,
    asset_key: &str,
) {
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
    let mut first = fixture::source_object(input, asset_key.to_owned());
    first.scale = [1.35, 0.72, 1.0];
    let mut second = first.clone();
    second.id = format!("{}-coplanar-msaa-instance-b", input.entity_id);
    let camera_position = camera.camera.position;
    let camera_target = camera.camera.target.unwrap_or([0.0; 3]);
    let toward_camera: [f32; 3] =
        std::array::from_fn(|axis| camera_position[axis] - camera_target[axis]);
    let camera_distance = toward_camera
        .into_iter()
        .map(|component| f64::from(component).powi(2))
        .sum::<f64>()
        .sqrt();
    assert!(camera_distance.is_finite() && camera_distance > 0.0);
    // 正交投影下沿相机轴平移1 uu保持同一屏幕覆盖，并给近owner明确的厘米级深度间隔。
    second.position = std::array::from_fn(|axis| {
        first.position[axis] + (f64::from(toward_camera[axis]) / camera_distance) as f32
    });
    let source = CanvasSceneSnapshot {
        objects: vec![first, second],
        ..empty
    };
    let (asset, occluder, _) = fixture::assets(input);
    let assets = RenderAssetSnapshot {
        meshes: vec![asset, occluder],
        ..Default::default()
    };
    let mut config = interaction_frames::config("direct");
    config.scene_msaa = SceneMsaaMode::Msaa4x;
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config)
        .expect("真实CAD owner边4×场景MSAA须通过生产程序准入");
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    renderer.set_interaction_highlights(true);
    renderer.set_assets(&assets);
    renderer.set_scene(&source);
    fixture::warm(
        &mut renderer,
        context,
        &request,
        "coplanar-warm-multiowner-msaa4",
    );
    let edge_pixels = public_canvas::validate(
        &mut renderer,
        context,
        &request,
        "orthographic-multiowner-msaa4",
    );
    assert_eq!(edge_pixels.len(), 1, "MSAA完全重叠时只显示近owner ID");

    let mut interactive = source.clone();
    interactive.objects[0].selected = true;
    interactive.objects[1].hovered = true;
    let highlighted_ids = public_canvas::validate_interaction_highlights(
        &mut renderer,
        context,
        &request,
        &interactive,
        "orthographic-multiowner-msaa4",
        1,
    );
    assert_eq!(highlighted_ids.len(), 1);
    let all_instances = public_canvas::capture(
        &mut renderer,
        context,
        &request,
        CanvasDisplayStyle::Shaded,
        "orthographic-multiowner-msaa4-overlap-all",
    );
    let mut near_only_scene = interactive.clone();
    near_only_scene.objects.remove(0);
    renderer.set_scene(&near_only_scene);
    let near_only = public_canvas::capture(
        &mut renderer,
        context,
        &request,
        CanvasDisplayStyle::Shaded,
        "orthographic-multiowner-msaa4-overlap-near-only",
    );
    // 数值Object ID按当前场景对象目录分配；跨场景必须以同屏交集映射owner。
    let mut near_foreground_pixels = 0;
    let mut id_overlap = std::collections::BTreeMap::<u32, usize>::new();
    for pixel in 0..64 * 64 {
        if near_only.1[0].3[pixel] == 0 {
            continue;
        }
        near_foreground_pixels += 1;
        let full_id = all_instances.1[0].3[pixel];
        if full_id != 0 {
            *id_overlap.entry(full_id).or_default() += 1;
        }
    }
    let (near_id, overlap_pixels) = id_overlap
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .expect("双实例必须保有近owner的实际重叠ID");
    assert_eq!(
        overlap_pixels, near_foreground_pixels,
        "沿相机轴重叠的近owner必须覆盖完整单实例ID区域"
    );
    let mut near_owner_pixels = 0;
    let mut hidden_selected_edge_leaks = 0;
    for pixel in 0..64 * 64 {
        if all_instances.1[0].3[pixel] != near_id {
            continue;
        }
        near_owner_pixels += 1;
        let range = pixel * 4..pixel * 4 + 4;
        if all_instances.0[range.clone()] != near_only.0[range] {
            hidden_selected_edge_leaks += 1;
        }
    }
    assert!(near_owner_pixels > 0, "双实例图中须存在近owner覆盖");
    assert_eq!(
        hidden_selected_edge_leaks, 0,
        "选中远owner边不能泄漏到近owner的MSAA可见颜色"
    );

    let targets = renderer.scene.targets.as_ref().expect("生产MSAA帧附件");
    assert_eq!(targets.hdr_attachment().texture().sample_count(), 4);
    assert_eq!(targets.depth.texture().sample_count(), 4);
    assert_eq!(targets.hdr.texture().sample_count(), 1);
    let report = serde_json::json!({
        "status": "passed",
        "case": "orthographic-multiowner-msaa4",
        "backend": format!("{:?}", context.adapter().get_info().backend),
        "scene_samples": targets.hdr_attachment().texture().sample_count(),
        "main_depth_samples": targets.depth.texture().sample_count(),
        "resolved_hdr_samples": targets.hdr.texture().sample_count(),
        "ordinary_owner_edges_visible": !edge_pixels.is_empty(),
        "selected_hovered_owner_edges_visible": !highlighted_ids.is_empty(),
        "distinct_object_ids": highlighted_ids.len(),
        "near_owner_pixels": near_owner_pixels,
        "hidden_selected_edge_color_leaks": hidden_selected_edge_leaks,
        "aovs": ["depth", "normal_roughness", "object_id"],
        "aov_isolation": "verified by public canvas readback",
        "performance": "unmeasured",
    });
    super::super::super::image::save(
        "coplanar-orthographic-multiowner-msaa4-contract",
        "json",
        &serde_json::to_vec_pretty(&report).unwrap(),
    );
}
