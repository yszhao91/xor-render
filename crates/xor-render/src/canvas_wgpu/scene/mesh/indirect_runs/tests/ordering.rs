//! 固定count消费原Args连续范围；空洞、透明边线与LOD真实bin位置均不得重排。
use super::*;
use crate::canvas_wgpu::scene::visibility::lod::LodBinInput;
use crate::production::RenderAlphaMode;

#[test]
fn original_a_b_a_order_and_filtered_holes_are_barriers() {
    let a = batch("A", true);
    let b = batch("B", true);
    let runs = IndirectBatchRuns::build(&mesh(vec![a.clone(), b, a.clone()])).unwrap();
    assert_eq!(
        ranges(&runs.visible.surface),
        [(0..1, 0), (1..2, 1), (2..3, 2)]
    );
    let mut shaded = a.clone();
    shaded.always_shaded = true;
    let mut empty = shaded.clone();
    empty.indices = 0..0;
    empty.edge_indices = 0..0;
    let input = mesh(vec![shaded.clone(), empty, shaded.clone(), a, shaded]);
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(
        ranges(&runs.visible.surface),
        [(0..1, 0), (2..3, 2), (3..4, 3), (4..5, 4)]
    );
    assert_eq!(
        ranges(&runs.visible.wireframe_surface),
        [(0..1, 0), (2..3, 2), (4..5, 4)]
    );
    assert_eq!(
        ranges(&runs.visible.edges),
        [(0..1, 0), (2..3, 2), (3..4, 3), (4..5, 4)]
    );
}

#[test]
fn lod_ranges_follow_actual_level_bins_and_validate_base_mapping() {
    let mut input = mesh(vec![batch("A", true), batch("B", true), batch("A", true)]);
    input.lod.bins = [(0, 0), (0, 1), (1, 0), (2, 0), (2, 1)]
        .into_iter()
        .map(|(base_batch, level)| LodBinInput {
            base_batch,
            level,
            sources: base_batch..base_batch + 1,
            geometry: GeometryDrawAddress {
                page: GeometryPageSlot(0),
                triangles: 3 * level..3 * level + 3,
                edges: 2 * level..2 * level + 2,
            },
        })
        .collect();
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(
        ranges(&runs.visible.surface),
        [(0..1, 0), (1..2, 1), (2..3, 2)]
    );
    assert_eq!(ranges(&runs.lod.surface), [(0..2, 0), (2..3, 1), (3..5, 2)]);
    assert_eq!(ranges(&runs.lod.edges), [(0..2, 0), (2..3, 1), (3..5, 2)]);
    // 粗层真实Args可为空；不能仅凭原base几何跨过此bin读取整段参数。
    input.lod.bins[1].geometry.triangles = 0..0;
    input.lod.bins[1].geometry.edges = 0..0;
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(ranges(&runs.lod.surface), [(0..1, 0), (2..3, 1), (3..5, 2)]);
    assert_eq!(ranges(&runs.lod.edges), [(0..1, 0), (2..3, 1), (3..5, 2)]);
    input.lod.bins[4].base_batch = 99;
    assert!(matches!(
        IndirectBatchRuns::build(&input),
        Err(crate::canvas_wgpu::CanvasRenderError::InvalidSceneInstance { .. })
    ));
}

#[test]
fn blend_surfaces_are_excluded_but_edges_remain_ordered_singletons() {
    let mut opaque = batch("shared-binding", true);
    opaque.always_shaded = true;
    let mut blend = opaque.clone();
    blend.material.surface.alpha_mode = RenderAlphaMode::Blend;
    assert_eq!(opaque.material_key, blend.material_key);
    let input = mesh(vec![opaque.clone(), blend.clone(), blend, opaque]);
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(ranges(&runs.visible.surface), [(0..1, 0), (3..4, 3)]);
    assert_eq!(
        ranges(&runs.visible.wireframe_surface),
        [(0..1, 0), (3..4, 3)]
    );
    assert_eq!(
        ranges(&runs.visible.edges),
        [(0..1, 0), (1..2, 1), (2..3, 2), (3..4, 3)]
    );
}
