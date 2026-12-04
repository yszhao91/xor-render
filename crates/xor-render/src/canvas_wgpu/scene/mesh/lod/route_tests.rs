//! CPU 检查实际目录 ABI/来源映射；不是 GPU 选层或图像验收。
use super::*;
use crate::production::RenderMeshLodValidationError as Error;

fn geometry(triangles: std::ops::Range<u32>, edges: std::ops::Range<u32>) -> LodSubmeshGeometry {
    LodSubmeshGeometry {
        triangles,
        edges,
        material_slot: 2,
    }
}

#[test]
fn candidates_are_nonoverlapping_but_every_level_maps_to_original_source() {
    let batches = [LodSourceBatch {
        source_draws: 0..65,
        levels: vec![geometry(0..6, 6..16), geometry(16..19, 19..25)],
    }];
    let plan = LodRouteCatalogPlan::new(65, 25, &batches).unwrap();
    assert_eq!(plan.source_count, 65);
    assert_eq!(plan.candidate_count, 130);
    assert_eq!(
        plan.rows,
        [[0, 65, 0, 6, 6, 10, 0, 0], [65, 130, 16, 3, 19, 6, 0, 1]]
    );
    assert_eq!(std::mem::size_of_val(&plan.rows[0]), 32);
    for row in &plan.rows {
        for candidate in row[0]..row[1] {
            let source_draw = row[6] + candidate - row[0];
            assert!(source_draw < plan.source_count);
            assert_eq!(source_draw, candidate % 65);
        }
    }
}

#[test]
fn separate_submesh_sources_and_unrouted_base_still_have_unique_source_segments() {
    let batches = [
        LodSourceBatch {
            source_draws: 0..2,
            levels: vec![geometry(0..6, 6..16), geometry(16..19, 19..25)],
        },
        LodSourceBatch {
            source_draws: 2..4,
            levels: vec![geometry(25..28, 28..34)],
        },
    ];
    let plan = LodRouteCatalogPlan::new(4, 34, &batches).unwrap();
    assert_eq!(plan.rows[2], [4, 6, 25, 3, 28, 6, 2, 0]);
    assert_eq!((plan.source_count, plan.candidate_count), (4, 6));
}

#[test]
fn whole_plan_rejects_bad_bounds_material_or_source_overlap() {
    let mut batches = [LodSourceBatch {
        source_draws: 0..2,
        levels: vec![geometry(0..6, 6..16), geometry(16..19, 19..25)],
    }];
    assert!(matches!(
        LodRouteCatalogPlan::new(2, 24, &batches),
        Err(Error::InvalidRoute)
    ));
    batches[0].levels[1].material_slot = 3;
    assert!(matches!(
        LodRouteCatalogPlan::new(2, 25, &batches),
        Err(Error::InvalidRoute)
    ));
    let overlap = [
        LodSourceBatch {
            source_draws: 0..2,
            levels: vec![geometry(0..6, 6..16)],
        },
        LodSourceBatch {
            source_draws: 1..3,
            levels: vec![geometry(0..6, 6..16)],
        },
    ];
    assert!(matches!(
        LodRouteCatalogPlan::new(3, 16, &overlap),
        Err(Error::InvalidRoute)
    ));
}

#[test]
fn candidate_expansion_is_checked_even_when_source_domain_fits_u32() {
    let batches = [LodSourceBatch {
        source_draws: 0..u32::MAX,
        levels: vec![geometry(0..3, 3..9), geometry(0..3, 3..9)],
    }];
    assert!(matches!(
        LodRouteCatalogPlan::new(u64::from(u32::MAX), 9, &batches),
        Err(Error::CapacityExceeded)
    ));
    assert!(matches!(
        LodRouteCatalogPlan::new(u64::MAX, 9, &[]),
        Err(Error::CapacityExceeded)
    ));
}
