//! 多实例共享地形地址；验证候选、页内地址、HLOD边界及极小页回退。
use super::compact_terrain_bins;
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget,
    scene::{
        mesh::{GeometryDrawAddress, GeometryPageExtent, GeometryPageSlot, SceneLodPayload},
        visibility::lod::{LodBinInput, LodError, LodResourcePlan, LodSource},
    },
};

fn fixture() -> (SceneLodPayload, Vec<LodBinInput>) {
    let sources = vec![
        LodSource {
            levels: [0, 64, 1, 1],
            ..Default::default()
        };
        2
    ];
    let lod = SceneLodPayload {
        sources,
        errors: vec![LodError::default(); 64],
        ..Default::default()
    };
    let bins = (0..64)
        .map(|level| LodBinInput {
            base_batch: 0,
            level,
            sources: 0..2,
            geometry: GeometryDrawAddress {
                page: GeometryPageSlot(0),
                triangles: level * 6..level * 6 + 6,
                edges: level * 4..level * 4 + 4,
            },
        })
        .collect();
    (lod, bins)
}

#[test]
fn independent_instances_share_the_complete_choice_table_and_only_two_candidate_slots() {
    let (mut lod, mut bins) = fixture();
    let bases: Vec<_> = (0..64).collect();
    lod.terrain_choices = compact_terrain_bins(&lod, &mut bins, &bases, u64::MAX).unwrap();
    assert_eq!(bins.len(), 2);
    assert_eq!(bins[0].sources, 0..1);
    assert_eq!(bins[1].sources, 1..2);
    assert_eq!(bins[0].terrain_choice_offset(), Some(0));
    assert_eq!(bins[1].terrain_choice_offset(), Some(0));
    assert_eq!(lod.terrain_choices.len(), 64);
    for (i, row) in lod.terrain_choices.iter().enumerate() {
        let level = i as u32;
        assert_eq!(row, &[6 * level, 6, 4 * level, 4, level, 0, 0, 0]);
    }
    lod.bins = bins;
    let pages = [GeometryPageExtent {
        vertices: 80,
        indices: 384,
    }];
    let (budget, _lease) = ResourceBudget::with_initial(u64::MAX, 0);
    let plan = |lod: &SceneLodPayload| {
        LodResourcePlan::new(&wgpu::Limits::default(), lod.input(&pages), &budget)
    };
    let actual = plan(&lod).unwrap();
    assert_eq!(
        actual.draw_count_args_lease().bytes(),
        2 * 40 * crate::canvas_wgpu::scene::MAX_VIEWPORTS as u64
    );
    assert_eq!(actual.hlod_catalog_lease().bytes(), 66 * 32);
    drop(actual);
    lod.terrain_choices[17][4] = 80;
    assert!(plan(&lod).is_err());
    lod.terrain_choices[17][4] = 17;
    lod.terrain_choices.pop();
    assert!(plan(&lod).is_err());
}

#[test]
fn levels_spanning_physical_pages_keep_fixed_fragments() {
    let (lod, mut bins) = fixture();
    bins[33].geometry.page = GeometryPageSlot(1);
    let choices = compact_terrain_bins(&lod, &mut bins, &[], u64::MAX).unwrap();
    assert_eq!(bins.len(), 64);
    assert_eq!(bins[33].geometry.page, GeometryPageSlot(1));
    assert!(choices.is_empty());
    assert!(compact_terrain_bins(&lod, &mut bins, &[9; 64], u64::MAX).is_err());
}
