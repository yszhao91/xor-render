use super::super::{CopyDomain, CopyFragmentReceipt, ReplayableCopyReceipt};

fn fragment(range: std::ops::Range<u64>) -> CopyFragmentReceipt {
    CopyFragmentReceipt::new(
        CopyDomain::EnvironmentParameters,
        range.end - range.start,
        range,
    )
}

#[test]
fn partial_fragment_completion_does_not_publish_whole_copy() {
    let a = fragment(0..60);
    let b = fragment(60..64);
    let receipt = ReplayableCopyReceipt::seal(
        CopyDomain::EnvironmentParameters,
        0..64,
        vec![a.clone(), b.clone()],
    );
    assert!(!receipt.is_completed());
    assert!(!receipt.is_cancelled_or_idle());
    a.completed();
    assert!(!receipt.is_completed());
    b.completed();
    assert!(receipt.is_completed());
    assert!(!receipt.is_cancelled_or_idle());
}

#[test]
fn any_replay_completion_is_shared_and_idempotent() {
    let original = fragment(0..64);
    let replay = original.clone();
    let receipt =
        ReplayableCopyReceipt::seal(CopyDomain::EnvironmentParameters, 0..64, vec![original]);
    replay.completed();
    replay.completed();
    assert!(receipt.is_completed());
}

#[test]
fn final_retirement_allows_retry_but_never_overwrites_complete() {
    let a = fragment(0..64);
    let receipt =
        ReplayableCopyReceipt::seal(CopyDomain::EnvironmentParameters, 0..64, vec![a.clone()]);
    a.retired_uncompleted();
    assert!(!receipt.is_completed());
    assert!(receipt.is_cancelled_or_idle());
    let b = fragment(0..64);
    let completed =
        ReplayableCopyReceipt::seal(CopyDomain::EnvironmentParameters, 0..64, vec![b.clone()]);
    b.completed();
    b.retired_uncompleted();
    assert!(completed.is_completed());
    assert!(!completed.is_cancelled_or_idle());
}

#[test]
fn separate_equal_range_receipts_do_not_cross_complete() {
    let a = fragment(0..64);
    let b = fragment(0..64);
    let first =
        ReplayableCopyReceipt::seal(CopyDomain::EnvironmentParameters, 0..64, vec![a.clone()]);
    let second = ReplayableCopyReceipt::seal(CopyDomain::EnvironmentParameters, 0..64, vec![b]);
    a.completed();
    assert!(first.is_completed());
    assert!(!second.is_completed());
}

#[test]
#[should_panic]
fn missing_tail_cannot_seal_full_range() {
    ReplayableCopyReceipt::seal(
        CopyDomain::EnvironmentParameters,
        0..64,
        vec![fragment(0..60)],
    );
}

#[test]
#[should_panic]
fn overlap_cannot_seal_full_range() {
    ReplayableCopyReceipt::seal(
        CopyDomain::EnvironmentParameters,
        0..64,
        vec![fragment(0..60), fragment(56..64)],
    );
}

#[test]
#[should_panic]
fn empty_set_cannot_publish_vacuous_completion() {
    ReplayableCopyReceipt::seal(CopyDomain::EnvironmentParameters, 0..64, vec![]);
}

#[test]
#[should_panic]
fn different_domain_cannot_seal_source_proof() {
    ReplayableCopyReceipt::seal(CopyDomain::EnvironmentSource, 0..64, vec![fragment(0..64)]);
}
