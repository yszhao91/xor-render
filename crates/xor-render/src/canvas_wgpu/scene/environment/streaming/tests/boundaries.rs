use super::super::super::dispatch::DiffuseDispatch;
use super::super::super::{layout::EnvironmentLayout, recipes::RecipePlan};
use super::super::{
    batch::select,
    types::{
        BatchRange, CandidateProgressSnapshot, FRAME_EVALUATION_QUOTA, SOURCE_COPY_QUOTA,
        TOTAL_EVALUATION_QUOTA,
    },
};
use super::fixtures::{inputs, plan};
use crate::canvas_wgpu::{CanvasRenderError, uploads::EnvironmentReplaySnapshot};

#[test]
fn all_source_replay_is_charged_even_no_render_and_parameters_are_separate() {
    let (caps, original) = plan(1024, 65_535, DiffuseDispatch::SerialPixels, true);
    let mut input = inputs(&original, &caps, Default::default());
    input.replay = EnvironmentReplaySnapshot {
        source_bytes: SOURCE_COPY_QUOTA,
        has_source_journal: true,
        parameters_bytes: u64::MAX,
    };
    assert!(select(input).unwrap().is_none());
    for has_views in [true, false] {
        let mut input = inputs(&original, &caps, Default::default());
        input.has_renderable_views = has_views;
        input.replay = EnvironmentReplaySnapshot {
            source_bytes: SOURCE_COPY_QUOTA + 1,
            has_source_journal: true,
            parameters_bytes: 0,
        };
        assert!(matches!(
            select(input),
            Err(CanvasRenderError::InvalidEnvironment { .. })
        ));
    }
    let mut input = inputs(&original, &caps, Default::default());
    input.replay.parameters_bytes = u64::MAX;
    let source = select(input).unwrap().unwrap();
    assert_eq!(source.source_copy_bytes, 4 * 1024 * 1024);
    let mut input = inputs(&original, &caps, Default::default());
    input.replay.source_bytes = 1;
    assert!(
        select(input).is_err(),
        "有收费源日志不能伪报has_source_journal=false"
    );
}

#[test]
fn source_journal_blocks_new_rows_but_completed_source_can_continue_candidate_cook() {
    let (caps, original) = plan(4096, 65_535, DiffuseDispatch::Workgroup64, true);
    for bytes in [0, SOURCE_COPY_QUOTA] {
        let mut input = inputs(&original, &caps, Default::default());
        input.replay = EnvironmentReplaySnapshot {
            source_bytes: bytes,
            has_source_journal: true,
            parameters_bytes: 64,
        };
        assert!(select(input).unwrap().is_none());
        let progress = CandidateProgressSnapshot {
            source_rows_completed: 2048,
            ..Default::default()
        };
        let mut input = inputs(&original, &caps, progress);
        input.replay = EnvironmentReplaySnapshot {
            source_bytes: bytes,
            has_source_journal: true,
            parameters_bytes: 64,
        };
        let batch = select(input).unwrap().unwrap();
        assert!(matches!(batch.range, BatchRange::Recipes { start: 0, .. }));
        assert_eq!(batch.source_copy_bytes, 0);
        assert!(batch.evaluation_count <= FRAME_EVALUATION_QUOTA);
    }
}

#[test]
fn byte_and_evaluation_boundary_reject_without_restriping_or_larger_quota() {
    let (caps, original) = plan(1024, 65_535, DiffuseDispatch::SerialPixels, true);
    for (quota, expected_rows) in [(0, None), (8192, Some(1)), (8192 * 3, Some(3))] {
        let mut input = inputs(&original, &caps, Default::default());
        input.quota.source_copy_bytes = quota;
        let selected = select(input).unwrap();
        assert_eq!(
            selected.map(|p| p.range),
            expected_rows.map(|row_count| BatchRange::SourceRows {
                origin_y: 0,
                row_count
            })
        );
    }
    let mut input = inputs(&original, &caps, Default::default());
    input.quota.source_copy_bytes = 8191;
    assert!(select(input).is_err());
    let progress = CandidateProgressSnapshot {
        source_rows_completed: 512,
        ..Default::default()
    };
    for quota in [0, original.recipes[0].evaluations - 1] {
        let mut input = inputs(&original, &caps, progress);
        input.quota.frame_evaluations = quota;
        assert_eq!(
            select(input).unwrap_err(),
            CanvasRenderError::EnvironmentWorkBudgetExceeded {
                required: original.recipes[0].evaluations,
                max: quota
            }
        );
    }
    let mut input = inputs(&original, &caps, progress);
    input.quota.frame_evaluations = original.recipes[0].evaluations;
    assert_eq!(
        select(input).unwrap().unwrap().range,
        BatchRange::Recipes { start: 0, end: 1 }
    );
    let mut input = inputs(&original, &caps, progress);
    input.quota.frame_evaluations = FRAME_EVALUATION_QUOTA + 1;
    assert!(select(input).is_err());
    let mut input = inputs(&original, &caps, progress);
    input.quota.source_copy_bytes = SOURCE_COPY_QUOTA + 1;
    assert!(select(input).is_err());
}

#[test]
fn malformed_frontiers_work_sums_and_checked_overflows_are_early_errors() {
    let (caps, original) = plan(1024, 65_535, DiffuseDispatch::SerialPixels, true);
    for progress in [
        CandidateProgressSnapshot {
            source_rows_completed: 513,
            ..Default::default()
        },
        CandidateProgressSnapshot {
            recipe_prefix_completed: 1,
            ..Default::default()
        },
        CandidateProgressSnapshot {
            source_rows_completed: 512,
            recipe_prefix_completed: original.recipes.len() + 1,
            batch_pending: false,
        },
    ] {
        assert!(select(inputs(&original, &caps, progress)).is_err());
    }
    let mut corrupt = original.clone();
    corrupt.evaluations += 1;
    assert!(select(inputs(&corrupt, &caps, Default::default())).is_err());
    corrupt = original.clone();
    corrupt.recipes[0].evaluations = u64::MAX;
    assert_eq!(
        select(inputs(&corrupt, &caps, Default::default())).unwrap_err(),
        CanvasRenderError::EnvironmentCapacityOverflow
    );
    corrupt = original.clone();
    corrupt.recipes[0].evaluations += TOTAL_EVALUATION_QUOTA;
    corrupt.evaluations += TOTAL_EVALUATION_QUOTA;
    assert!(matches!(
        select(inputs(&corrupt, &caps, Default::default())),
        Err(CanvasRenderError::EnvironmentWorkBudgetExceeded {
            max: TOTAL_EVALUATION_QUOTA,
            ..
        })
    ));
    let progress = CandidateProgressSnapshot {
        source_rows_completed: 512,
        recipe_prefix_completed: original.recipes.len(),
        batch_pending: false,
    };
    assert!(
        select(inputs(&original, &caps, progress))
            .unwrap()
            .is_none()
    );
    let mut input = inputs(&original, &caps, Default::default());
    input.has_renderable_views = false;
    input.source_extent = [0, 0];
    assert!(select(input).is_err());
    let mut input = inputs(&original, &caps, Default::default());
    input.source_extent = [1026, 513];
    assert!(select(input).is_err(), "载荷与另一尺寸的旧recipe不能混计划");
}

#[test]
fn bounded_selection_keeps_requested_capability_mode_at_exact_shared_and_group_thresholds() {
    for (groups, shared, expected) in [
        (31, 1024, DiffuseDispatch::SerialPixels),
        (32, 1023, DiffuseDispatch::SerialPixels),
        (32, 1024, DiffuseDispatch::Workgroup64),
    ] {
        let (mut caps, _) = plan(1024, groups, DiffuseDispatch::SerialPixels, true);
        caps.limits.max_compute_workgroup_storage_size = shared;
        assert_eq!(DiffuseDispatch::production_default(&caps), expected);
        let layout = EnvironmentLayout::new(&caps, [1024, 512], 1024 * 512 * 8).unwrap();
        let original =
            RecipePlan::new_with_dispatch(&layout, &caps, true, TOTAL_EVALUATION_QUOTA, expected)
                .unwrap();
        let source = select(inputs(&original, &caps, Default::default()))
            .unwrap()
            .unwrap();
        assert_eq!(
            source.range,
            BatchRange::SourceRows {
                origin_y: 0,
                row_count: 512
            }
        );
        let progress = CandidateProgressSnapshot {
            source_rows_completed: 512,
            ..Default::default()
        };
        let cook = select(inputs(&original, &caps, progress)).unwrap().unwrap();
        assert!(matches!(cook.range, BatchRange::Recipes { start: 0, .. }));
        assert_eq!(original.diffuse_dispatch, expected);
        assert_eq!(original.evaluations, 92_804_600);
        assert!(cook.evaluation_count <= FRAME_EVALUATION_QUOTA);
    }
}
