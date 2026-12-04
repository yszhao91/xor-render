//! 通过公开 Renderer API 捕获边线与逐视图 AOV/ID。
use super::super::super::shared_surface;
use crate::{
    canvas::RenderCanvasRequest,
    canvas_scene::{CanvasDisplayStyle, CanvasSceneSnapshot},
    canvas_wgpu::WgpuCanvasRenderer,
};

pub(super) fn validate(
    renderer: &mut WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    request: &RenderCanvasRequest,
    label: &str,
) -> Vec<u32> {
    let surface = capture(
        renderer,
        context,
        request,
        CanvasDisplayStyle::Shaded,
        label,
    );
    let combined = capture(
        renderer,
        context,
        request,
        CanvasDisplayStyle::ShadedEdges,
        label,
    );
    let surface_pixels = surface.0.as_chunks::<4>().0;
    let combined_pixels = combined.0.as_chunks::<4>().0;
    let color_differences = surface_pixels
        .iter()
        .zip(combined_pixels)
        .filter(|(surface, combined)| surface != combined)
        .count();
    assert!(color_differences > 0, "公开Canvas调用没有输出真实边线");
    assert_eq!(surface.1.len(), 1);
    assert_eq!(combined.1.len(), 1);
    assert_eq!(
        surface.1[0].1, combined.1[0].1,
        "边线不能写入Surface depth AOV"
    );
    assert_eq!(
        surface.1[0].2, combined.1[0].2,
        "边线不能改变Normal/Roughness AOV"
    );
    assert_eq!(surface.1[0].3, combined.1[0].3, "边线不能写入Object ID AOV");
    assert!(
        surface.1[0].3.iter().any(|id| *id != 0),
        "AOV对象身份不能为空"
    );
    let distinct_ids = surface.1[0]
        .3
        .iter()
        .copied()
        .filter(|id| *id != 0)
        .collect::<std::collections::BTreeSet<_>>();
    let surface_hits = surface
        .2
        .iter()
        .map(|hit| (hit.pixel, hit.object_id.as_deref()))
        .collect::<Vec<_>>();
    let combined_hits = combined
        .2
        .iter()
        .map(|hit| (hit.pixel, hit.object_id.as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(
        surface_hits, combined_hits,
        "公开ID查询的像素和对象身份须与同场景Surface保持一致"
    );
    let report = serde_json::json!({
        "status": "passed",
        "case": label,
        "entry": "WgpuCanvasRenderer::render_with_context_and_outputs",
        "projection": "orthographic",
        "viewport_rect": [
            request.rect.x,
            request.rect.y,
            request.rect.width,
            request.rect.height,
        ],
        "target_extent_pixels": [64, 64],
        "aovs": ["depth", "normal_roughness", "object_id"],
        "output_color_pixels_changed_by_edges": color_differences,
        "surface_depth_samples": surface.1[0].1.len(),
        "nonzero_object_id_samples": surface.1[0].3.iter().filter(|id| **id != 0).count(),
        "distinct_nonzero_object_ids": distinct_ids.len(),
        "id_queries": surface.2.len(),
    });
    super::super::super::image::save(
        &format!("coplanar-{label}-public-canvas"),
        "json",
        &serde_json::to_vec_pretty(&report).unwrap(),
    );
    distinct_ids.into_iter().collect()
}

pub(super) fn validate_interaction_highlights(
    renderer: &mut WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    request: &RenderCanvasRequest,
    source: &CanvasSceneSnapshot,
    label: &str,
    expected_visible_ids: usize,
) -> Vec<u32> {
    let mut unhighlighted_scene = source.clone();
    for object in &mut unhighlighted_scene.objects {
        object.selected = false;
        object.hovered = false;
    }
    renderer.set_scene(&unhighlighted_scene);
    let unhighlighted = capture(
        renderer,
        context,
        request,
        CanvasDisplayStyle::Shaded,
        &format!("{label}-unhighlighted"),
    );
    renderer.set_scene(source);
    let highlighted = capture(
        renderer,
        context,
        request,
        CanvasDisplayStyle::Shaded,
        &format!("{label}-highlighted"),
    );
    let combined = capture(
        renderer,
        context,
        request,
        CanvasDisplayStyle::ShadedEdges,
        &format!("{label}-highlighted"),
    );
    let changed_pixels = unhighlighted
        .0
        .as_chunks::<4>()
        .0
        .iter()
        .zip(highlighted.0.as_chunks::<4>().0)
        .filter(|(before, after)| before != after)
        .count();
    assert!(changed_pixels > 0, "公开Canvas调用没有输出选中/悬停边线");
    assert_eq!(unhighlighted.1.len(), 1);
    assert_eq!(highlighted.1.len(), 1);
    assert_eq!(combined.1.len(), 1);
    assert_eq!(unhighlighted.1[0].1, highlighted.1[0].1);
    assert_eq!(unhighlighted.1[0].2, highlighted.1[0].2);
    assert_eq!(unhighlighted.1[0].3, highlighted.1[0].3);
    assert_eq!(highlighted.1[0].1, combined.1[0].1);
    assert_eq!(highlighted.1[0].2, combined.1[0].2);
    assert_eq!(highlighted.1[0].3, combined.1[0].3);
    let distinct_ids = highlighted.1[0]
        .3
        .iter()
        .copied()
        .filter(|id| *id != 0)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        distinct_ids.len(),
        expected_visible_ids,
        "可见实例Object ID数"
    );
    let report = serde_json::json!({
        "status": "passed",
        "case": label,
        "entry": "WgpuCanvasRenderer::render_with_context_and_outputs",
        "interaction": ["selected", "hovered"],
        "color_pixels_changed_vs_unhighlighted": changed_pixels,
        "aovs": ["depth", "normal_roughness", "object_id"],
        "depth_normal_object_id_unchanged": true,
        "distinct_nonzero_object_ids": distinct_ids.len(),
    });
    super::super::super::image::save(
        &format!("coplanar-{label}-public-interaction"),
        "json",
        &serde_json::to_vec_pretty(&report).unwrap(),
    );
    distinct_ids.into_iter().collect()
}

pub(super) fn capture(
    renderer: &mut WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    request: &RenderCanvasRequest,
    style: CanvasDisplayStyle,
    label: &str,
) -> shared_surface::CapturedFrame {
    renderer.set_display_style(style);
    let mut request = request.clone();
    request.auxiliary_outputs = shared_surface::ALL;
    let encoded = shared_surface::encode(renderer, context, [64, 64], &[request]).unwrap();
    shared_surface::submit(
        encoded,
        context,
        &format!("coplanar-{label}-public-{style:?}"),
    )
}
