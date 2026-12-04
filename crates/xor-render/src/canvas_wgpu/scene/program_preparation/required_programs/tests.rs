//! Direct-only临时候选不得复用Visible-only的空计划短路。
use super::*;

#[test]
fn direct_only_required_stage_is_not_empty_when_visible_and_optional_are_absent() {
    let empty = RequiredProgramStage {
        visible: None,
        direct: None,
    };
    assert!(empty.is_empty());
    let receipt = super::super::budget::ProgramBudget::default()
        .admit_direct(0, 0b0001, false)
        .unwrap();
    let direct_only = RequiredProgramStage {
        visible: None,
        direct: Some(RequiredDirectStage { receipt }),
    };
    assert!(!direct_only.is_empty());
    // 这是原transaction early-return的同一is_empty；真正checked工厂仍须GPU合同验证。
    let optional_pending = false;
    let would_return_empty = !optional_pending && direct_only.is_empty();
    assert!(!would_return_empty);
}
