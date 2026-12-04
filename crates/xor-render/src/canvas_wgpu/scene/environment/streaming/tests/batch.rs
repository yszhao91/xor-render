use super::super::super::dispatch::DiffuseDispatch;
use super::super::{
    access::{AccessRole, plan_access},
    batch::select,
    types::{BatchRange, CandidateProgressSnapshot, FRAME_EVALUATION_QUOTA, SOURCE_COPY_QUOTA},
};
use super::fixtures::{expected_evaluations, inputs, plan};
use crate::AccessMode;

#[test]
fn original_source_and_recipe_ranges_cover_default_maximum_npot_and_low_capabilities() {
    for (width, groups, mode, dfg) in [
        (1024, 65_535, DiffuseDispatch::SerialPixels, true),
        (4096, 65_535, DiffuseDispatch::Workgroup64, true),
        (258, 65_535, DiffuseDispatch::Workgroup64, false),
        (1024, 31, DiffuseDispatch::SerialPixels, true),
        (1024, 32, DiffuseDispatch::Workgroup64, true),
    ] {
        let (caps, original) = plan(width, groups, mode, dfg);
        let before: Vec<_> = original
            .recipes
            .iter()
            .map(|r| {
                (
                    bytemuck::bytes_of(&r.params).to_vec(),
                    r.groups,
                    r.evaluations,
                )
            })
            .collect();
        let mut progress = CandidateProgressSnapshot::default();
        let mut source_rows = Vec::new();
        let mut recipe_indices = Vec::new();
        let mut total_evaluations = 0;
        let mut iterations = 0;
        while let Some(batch) = select(inputs(&original, &caps, progress)).unwrap() {
            iterations += 1;
            assert!(iterations <= original.recipes.len() + width as usize);
            let accesses = plan_access(&original, progress, batch.range).unwrap();
            match batch.range {
                BatchRange::SourceRows {
                    origin_y,
                    row_count,
                } => {
                    assert_eq!(origin_y, progress.source_rows_completed);
                    let stride = (u64::from(width) * 8).div_ceil(256) * 256;
                    assert_eq!(batch.source_copy_bytes, stride * u64::from(row_count));
                    assert!(batch.source_copy_bytes <= SOURCE_COPY_QUOTA);
                    assert_eq!((batch.evaluation_count, batch.recipe_count), (0, 0));
                    assert_eq!(accesses.accesses.len(), 1);
                    assert_eq!(accesses.accesses[0].role, AccessRole::Panorama);
                    source_rows.extend(origin_y..origin_y + row_count);
                    progress.source_rows_completed += row_count;
                }
                BatchRange::Recipes { start, end } => {
                    assert_eq!(start, progress.recipe_prefix_completed);
                    assert_eq!(batch.source_copy_bytes, 0);
                    assert!(batch.evaluation_count <= FRAME_EVALUATION_QUOTA);
                    assert_eq!(batch.recipe_count as usize, end - start);
                    let expected = original.recipes[start..end]
                        .iter()
                        .map(|r| r.evaluations)
                        .sum::<u64>();
                    assert_eq!(batch.evaluation_count, expected);
                    for item in accesses
                        .accesses
                        .iter()
                        .filter(|a| a.role == AccessRole::RecipeParameters)
                    {
                        assert_eq!(item.mode, AccessMode::Read);
                        assert_eq!(
                            item.origin[0] as u64,
                            item.recipe_index.unwrap() as u64 * original.slab.stride
                        );
                    }
                    recipe_indices.extend(start..end);
                    total_evaluations += batch.evaluation_count;
                    progress.recipe_prefix_completed = end;
                }
            }
        }
        assert_eq!(source_rows, (0..width / 2).collect::<Vec<_>>());
        assert_eq!(
            recipe_indices,
            (0..original.recipes.len()).collect::<Vec<_>>()
        );
        assert_eq!(total_evaluations, expected_evaluations(width, dfg));
        assert_eq!(original.evaluations, total_evaluations);
        let after: Vec<_> = original
            .recipes
            .iter()
            .map(|r| {
                (
                    bytemuck::bytes_of(&r.params).to_vec(),
                    r.groups,
                    r.evaluations,
                )
            })
            .collect();
        assert_eq!(before, after);
    }
}

#[test]
fn four_k_source_copy_is_eight_disjoint_full_stride_batches_and_never_cook() {
    let (caps, original) = plan(4096, 65_535, DiffuseDispatch::Workgroup64, true);
    let mut progress = CandidateProgressSnapshot::default();
    for part in 0..8 {
        let batch = select(inputs(&original, &caps, progress)).unwrap().unwrap();
        assert_eq!(
            batch.range,
            BatchRange::SourceRows {
                origin_y: part * 256,
                row_count: 256
            }
        );
        assert_eq!(batch.source_copy_bytes, 8_388_608);
        assert_eq!(batch.evaluation_count, 0);
        assert_eq!(batch.staging_bytes, 8_388_608 + 32_767 + 255);
        progress.source_rows_completed += 256;
    }
    assert!(matches!(
        select(inputs(&original, &caps, progress))
            .unwrap()
            .unwrap()
            .range,
        BatchRange::Recipes { start: 0, .. }
    ));
    assert_eq!(original.evaluations, 195_040_760);
}

#[test]
fn cancellation_retry_is_identical_until_runtime_supplies_real_completed_frontier() {
    let (caps, original) = plan(1024, 65_535, DiffuseDispatch::Workgroup64, true);
    for progress in [
        CandidateProgressSnapshot::default(),
        CandidateProgressSnapshot {
            source_rows_completed: 512,
            recipe_prefix_completed: 17,
            batch_pending: false,
        },
    ] {
        let first = select(inputs(&original, &caps, progress)).unwrap().unwrap();
        let pending = CandidateProgressSnapshot {
            batch_pending: true,
            ..progress
        };
        assert!(select(inputs(&original, &caps, pending)).unwrap().is_none());
        let retry = select(inputs(&original, &caps, progress)).unwrap().unwrap();
        assert_eq!(first.range, retry.range);
        assert_eq!(first.evaluation_count, retry.evaluation_count);
        assert_eq!(first.source_copy_bytes, retry.source_copy_bytes);
    }
}
