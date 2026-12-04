//! 固定MDI只消费当前页；相同材质的A/B/A页不能重排或跨页绑定。
use super::*;
use crate::canvas_wgpu::scene::visibility::lod::LodBinInput;

#[test]
fn same_binding_splits_on_page_and_preserves_a_b_a_order() {
    let mut input = mesh(vec![batch("same", true); 4]);
    for (bin, page) in input.base_bins.iter_mut().zip([0, 0, 1, 0]) {
        bin.geometry.page = GeometryPageSlot(page);
    }
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(
        ranges(&runs.visible.surface),
        [(0..2, 0), (2..3, 2), (3..4, 3)]
    );
    assert_eq!(
        runs.visible
            .surface
            .iter()
            .map(|run| run.page.0)
            .collect::<Vec<_>>(),
        [0, 1, 0]
    );
    assert_eq!(
        ranges(&runs.visible.edges),
        [(0..2, 0), (2..3, 2), (3..4, 3)]
    );
}

#[test]
fn lod_runs_use_actual_level_page_and_physical_empty_barrier() {
    let mut input = mesh(vec![batch("same", true)]);
    input.lod.bins = [(0, false), (1, false), (0, true), (0, false)]
        .into_iter()
        .enumerate()
        .map(|(level, (page, empty))| LodBinInput {
            base_batch: 0,
            level: level as u32,
            sources: 0..1,
            geometry: GeometryDrawAddress {
                page: GeometryPageSlot(page),
                triangles: if empty { 0..0 } else { 0..3 },
                edges: 0..2,
            },
        })
        .collect();
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(ranges(&runs.lod.surface), [(0..1, 0), (1..2, 0), (3..4, 0)]);
    assert_eq!(ranges(&runs.lod.edges), [(0..1, 0), (1..2, 0), (2..4, 0)]);
    assert_eq!(runs.lod.surface[1].page, GeometryPageSlot(1));
}
