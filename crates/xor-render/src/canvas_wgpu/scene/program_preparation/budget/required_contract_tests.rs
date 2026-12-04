//! 原预算 Owner 的纯状态合同；需要新 API，仅列 After，不作为 Before 编译红。
use super::*;

fn optional_snapshot(budget: &ProgramBudget, receipt: CreationReceipt) -> SceneProgramDiagnostics {
    budget.snapshot(
        Families::default().with_coating_pipelines(128),
        false,
        128,
        receipt,
    )
}

#[test]
fn required_four_eight_do_not_consume_optional_128_or_increment_optional_attempts() {
    for (legacy, width) in [(false, 4), (true, 8)] {
        let mut budget = ProgramBudget::default();
        let mut receipt = budget.admit_required(0, width, legacy).unwrap();
        assert_eq!(receipt.pipelines, width);
        assert_eq!(receipt.cpu_ns, 0);
        receipt.cpu_ns = 19;
        budget.observe_required(receipt, false);
        let mut report = optional_snapshot(&budget, CreationReceipt::default());
        budget.snapshot_required(&mut report, width, true, legacy, receipt);
        assert_eq!(report.prepared_pipelines, 128);
        assert_eq!(report.pipeline_limit, 128);
        assert_eq!(report.frame_created_pipelines, 0);
        assert_eq!(report.creation_attempts, 0);
        assert_eq!(report.total_preparation_cpu_ns, 0);
        assert_eq!(report.budget_rejections, 0);
        assert_eq!(report.compilation_failures, 0);
        assert_eq!(report.required_visible_prepared_pipelines, width);
        assert_eq!(report.required_visible_pipeline_limit, width);
        assert_eq!(report.required_visible_frame_created_pipelines, width);
        assert_eq!(report.required_visible_frame_factory_cpu_ns, 19);
        assert_eq!(report.required_visible_creation_attempts, 1);
        assert_eq!(report.required_visible_total_factory_cpu_ns, 19);
        assert_eq!(report.required_visible_compilation_failures, 0);
    }
}

#[test]
fn required_capacity_accepts_partial_slots_rejects_overflow_and_legacy_half_pairs() {
    for legacy in [false, true] {
        let factor = if legacy { 2 } else { 1 };
        let width = 4 * factor;
        let budget = ProgramBudget::default();
        let baseline = optional_snapshot(&budget, CreationReceipt::default());
        for prepared_slots in 0..=4 {
            for requested_slots in 0..=4 {
                let prepared = prepared_slots * factor;
                let requested = requested_slots * factor;
                let receipt = budget.admit_required(prepared, requested, legacy);
                if prepared_slots + requested_slots <= 4 {
                    assert_eq!(receipt.unwrap().pipelines, requested);
                } else {
                    assert!(receipt.is_err());
                }
            }
        }
        for (prepared, requested) in [
            (width + 1, 0),
            (0, width + 1),
            (u32::MAX, 0),
            (0, u32::MAX),
            (u32::MAX, u32::MAX),
        ] {
            assert!(matches!(
                budget.admit_required(prepared, requested, legacy),
                Err(CanvasRenderError::ProgramPreparationFailed {
                    stage: "required visible surface capacity",
                    ..
                })
            ));
        }
        if legacy {
            for (prepared, requested) in [(1, 0), (0, 1), (2, 1), (1, 2)] {
                assert!(budget.admit_required(prepared, requested, legacy).is_err());
            }
        }
        assert_eq!(
            optional_snapshot(&budget, CreationReceipt::default()),
            baseline
        );
    }
}

#[test]
fn required_reuse_snapshot_is_idempotent_and_zero_receipt_never_creates_an_attempt() {
    let mut budget = ProgramBudget::default();
    let mut cold = budget.admit_required(0, 4, false).unwrap();
    cold.cpu_ns = 21;
    budget.observe_required(cold, false);
    let mut reused = budget.admit_required(4, 0, false).unwrap();
    reused.cpu_ns = u64::MAX;
    budget.observe_required(reused, true);
    let mut first = optional_snapshot(&budget, CreationReceipt::default());
    budget.snapshot_required(&mut first, 4, true, false, RequiredReceipt::default());
    let mut second = optional_snapshot(&budget, CreationReceipt::default());
    budget.snapshot_required(&mut second, 4, true, false, RequiredReceipt::default());
    assert_eq!(first, second);
    assert_eq!(first.required_visible_prepared_pipelines, 4);
    assert_eq!(first.required_visible_frame_created_pipelines, 0);
    assert_eq!(first.required_visible_frame_factory_cpu_ns, 0);
    assert_eq!(first.required_visible_creation_attempts, 1);
    assert_eq!(first.required_visible_total_factory_cpu_ns, 21);
    assert_eq!(first.required_visible_compilation_failures, 0);
}

#[test]
fn mixed_checked_failure_records_two_channels_without_inventing_frame_creation() {
    let mut budget = ProgramBudget::default();
    let mut required = budget.admit_required(0, 4, false).unwrap();
    required.cpu_ns = 17;
    budget.observe_required(required, true);
    budget.observe(123, true);
    // 仅建一个未发布的计账快照；真实设备失败及身份拒绝由 GPU 合同验证。
    let mut report = optional_snapshot(&budget, CreationReceipt::default());
    budget.snapshot_required(&mut report, 0, true, false, RequiredReceipt::default());
    assert_eq!(report.prepared_pipelines, 128);
    assert_eq!(report.creation_attempts, 1);
    assert_eq!(report.total_preparation_cpu_ns, 123);
    assert_eq!(report.compilation_failures, 1);
    assert_eq!(report.frame_created_pipelines, 0);
    assert_eq!(report.required_visible_prepared_pipelines, 0);
    assert_eq!(report.required_visible_pipeline_limit, 4);
    assert_eq!(report.required_visible_frame_created_pipelines, 0);
    assert_eq!(report.required_visible_frame_factory_cpu_ns, 0);
    assert_eq!(report.required_visible_creation_attempts, 1);
    assert_eq!(report.required_visible_total_factory_cpu_ns, 17);
    assert_eq!(report.required_visible_compilation_failures, 1);
}

#[test]
fn incapable_renderer_has_zero_required_limit_and_factory_cpu_total_saturates() {
    let mut budget = ProgramBudget::default();
    let mut absent = optional_snapshot(&budget, CreationReceipt::default());
    budget.snapshot_required(&mut absent, 0, false, false, RequiredReceipt::default());
    assert_eq!(absent.required_visible_pipeline_limit, 0);
    assert_eq!(absent.required_visible_prepared_pipelines, 0);
    assert_eq!(absent.required_visible_creation_attempts, 0);
    let mut receipt = budget.admit_required(0, 8, true).unwrap();
    receipt.cpu_ns = u64::MAX;
    budget.observe_required(receipt, true);
    budget.observe_required(receipt, false);
    let mut report = optional_snapshot(&budget, CreationReceipt::default());
    budget.snapshot_required(&mut report, 0, true, true, RequiredReceipt::default());
    assert_eq!(report.required_visible_creation_attempts, 2);
    assert_eq!(report.required_visible_total_factory_cpu_ns, u64::MAX);
    assert_eq!(report.required_visible_compilation_failures, 1);
    assert_eq!(report.total_preparation_cpu_ns, 0);
}
