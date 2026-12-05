//! 多fragment目录只扩Catalog/Args，不复制原source或同level候选段。
use super::{fixture, plan};
use crate::canvas_wgpu::scene::mesh::GeometryPageSlot;

#[test]
fn mixed_terrain_and_ordinary_lods_keep_draw_rows_before_choices_and_hlod_after_them() {
    use super::super::{LodCatalogInput, LodResourcePlan, LodViewParams, TERRAIN_CHOICE_BIT};
    use crate::canvas_wgpu::{resource_budget::ResourceBudget, scene::mesh::GeometryPageExtent};
    let (mut sources, mut errors, mut bins) = fixture();
    let mut terrain = sources[0];
    terrain.levels = [3, 64, 1, 1];
    sources.extend([terrain, sources[0]]);
    errors.extend([super::LodError::default(); 64]);
    let mut patch = bins[0].clone();
    patch.base_batch = 1;
    patch.sources = 3..4;
    patch.level = TERRAIN_CHOICE_BIT;
    bins.push(patch);
    for level in 0..3 {
        let mut ordinary = bins[level].clone();
        ordinary.base_batch = 2;
        ordinary.sources = 4..5;
        bins.push(ordinary);
    }
    let choices = [[30, 12, 4, 6, 2, 0, 0, 0]; 64];
    let plan = LodResourcePlan::new(
        &wgpu::Limits::default(),
        LodCatalogInput {
            sources: &sources,
            errors: &errors,
            bins: &bins,
            pages: &[GeometryPageExtent {
                vertices: 8,
                indices: 160,
            }],
            terrain_choices: &choices,
        },
        &ResourceBudget::with_initial(u64::MAX, 0).0,
    )
    .unwrap();
    let params = LodViewParams::new(&plan, 1, [[0.0; 4]; 4], [128, 128], 1.0).unwrap();
    assert_eq!(params.counts, [13, 7, 1, 13]);
    assert_eq!(params.levels[0][3], 71);
    assert_eq!(&plan.catalog[3][0..2], &[9, 10]);
    assert_eq!(&plan.catalog[4][0..2], &[10, 11]);
    assert_eq!(&plan.catalog[7..], &choices);
}

#[test]
fn each_level_may_have_different_fragment_count_with_one_candidate_span() {
    let (sources, errors, bins) = fixture();
    let mut fragments = Vec::new();
    for (level, bin) in bins.iter().enumerate() {
        for _ in 0..level + 1 {
            fragments.push(bin.clone());
        }
    }
    let paged = plan(&sources, &errors, &fragments).unwrap();
    let original = plan(&sources, &errors, &bins).unwrap();
    assert_eq!(paged.layout.source_count, 3);
    assert_eq!(
        paged.layout.candidate_count,
        original.layout.candidate_count
    );
    assert_eq!(paged.layout.sizes[4], original.layout.sizes[4]);
    assert_eq!(paged.layout.sizes[9], original.layout.sizes[9]);
    assert_eq!(paged.layout.bin_count, 6);
    assert_eq!(paged.base_batches, vec![0; 6]);
    assert_eq!(
        paged
            .catalog
            .iter()
            .map(|row| (row[0], row[1], row[6], row[7]))
            .collect::<Vec<_>>(),
        vec![
            (0, 3, 0, 0),
            (3, 6, 0, 1),
            (3, 6, 0, 1),
            (6, 9, 0, 2),
            (6, 9, 0, 2),
            (6, 9, 0, 2)
        ]
    );
}

#[test]
fn aliases_reject_foreign_page_changed_source_missing_level_and_reappearing_owner() {
    let (sources, errors, bins) = fixture();
    let mut aliases = bins.clone();
    aliases.insert(1, bins[0].clone());
    assert!(plan(&sources, &errors, &aliases).is_ok());
    aliases[1].sources = 1..3;
    assert!(plan(&sources, &errors, &aliases).is_err());
    aliases[1] = bins[0].clone();
    aliases[1].geometry.page = GeometryPageSlot(1);
    assert!(plan(&sources, &errors, &aliases).is_err());
    aliases[1] = bins[0].clone();
    aliases[1].geometry.triangles = 0..162;
    assert!(plan(&sources, &errors, &aliases).is_err());
    let mut nonadjacent = bins.clone();
    nonadjacent.push(bins[0].clone());
    assert!(plan(&sources, &errors, &nonadjacent).is_err());
    assert!(plan(&sources, &errors, &[bins[0].clone(), bins[2].clone()]).is_err());
}
