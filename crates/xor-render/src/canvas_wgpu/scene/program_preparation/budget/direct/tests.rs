//! 必须Direct与旧optional/Visible账本分项，手列有限计数，不模拟GPU工厂。
use super::*;
use crate::canvas_wgpu::scene::program_preparation::budget::{CreationReceipt, Families};

#[test]
fn direct_slots_do_not_consume_optional_zero_or_change_original_visible_counts() {
    for legacy in [false, true] {
        let mut budget = ProgramBudget::default();
        let optional = budget
            .admit(Families::default(), Families::default(), legacy, 0)
            .unwrap();
        let mut direct = budget.admit_direct(0, 0b0101, legacy).unwrap();
        direct.cpu_ns = 17;
        assert_eq!(direct.pipelines, if legacy { 4 } else { 2 });
        budget.observe_direct(direct, false);
        let mut out = budget.snapshot(Families::default(), legacy, 0, optional);
        budget.snapshot_direct(&mut out, 0b0101, legacy, direct);
        assert_eq!(
            (
                out.prepared_pipelines,
                out.pipeline_limit,
                out.creation_attempts
            ),
            (0, 0, 0)
        );
        assert_eq!(
            (
                out.required_visible_prepared_pipelines,
                out.required_visible_creation_attempts
            ),
            (0, 0)
        );
        assert!(out.required_direct_recorded);
        assert_eq!(
            (
                out.required_direct_prepared_mask,
                out.required_direct_frame_created_mask
            ),
            (5, 5)
        );
        assert_eq!(
            out.required_direct_pipeline_limit,
            if legacy { 8 } else { 4 }
        );
        assert_eq!(
            (
                out.required_direct_creation_attempts,
                out.required_direct_total_factory_cpu_ns
            ),
            (1, 17)
        );
        let stable = budget.admit_direct(0b0101, 0, legacy).unwrap();
        budget.observe_direct(stable, false);
        budget.snapshot_direct(&mut out, 0b0101, legacy, stable);
        assert_eq!(
            (
                out.required_direct_frame_created_pipelines,
                out.required_direct_frame_factory_cpu_ns
            ),
            (0, 0)
        );
        assert_eq!(out.required_direct_creation_attempts, 1);
    }
}

#[test]
fn direct_overlap_invalid_mask_and_failure_preserve_original_optional_receipt() {
    let mut budget = ProgramBudget::default();
    for (old, new) in [(1, 1), (0, 16), (16, 0), (255, 255)] {
        assert!(matches!(
            budget.admit_direct(old, new, false),
            Err(CanvasRenderError::ProgramPreparationFailed {
                stage: "required direct surface capacity",
                ..
            })
        ));
    }
    let remaining = budget.admit_direct(0b0101, 0b1010, true).unwrap();
    assert_eq!(remaining.pipelines, 4);
    budget.observe_direct(remaining, true);
    let mut out = budget.snapshot(Families::default(), true, 128, CreationReceipt::default());
    budget.snapshot_direct(&mut out, 0b0101, true, DirectReceipt::default());
    assert_eq!(
        (
            out.required_direct_creation_attempts,
            out.required_direct_compilation_failures
        ),
        (1, 1)
    );
    assert_eq!(
        (
            out.required_direct_prepared_pipelines,
            out.required_direct_frame_created_pipelines
        ),
        (4, 0)
    );
    assert_eq!(
        (
            out.pipeline_limit,
            out.budget_rejections,
            out.compilation_failures
        ),
        (128, 0, 0)
    );
}
