use super::super::{CopyDomain, CopyFragmentReceipt, EnvironmentReplaySnapshot};

#[test]
fn source_and_parameters_are_separate_and_all_old_sources_charge() {
    let mut snapshot = EnvironmentReplaySnapshot::default();
    let source_a = CopyFragmentReceipt::new(CopyDomain::EnvironmentSource, 512, 0..296);
    let source_b = CopyFragmentReceipt::new(CopyDomain::EnvironmentSource, 1024, 296..888);
    let params = CopyFragmentReceipt::new(CopyDomain::EnvironmentParameters, 64, 0..64);
    source_a.completed();
    snapshot.add_receipt(&source_a);
    snapshot.add_receipt(&source_b);
    snapshot.add_receipt(&params);
    assert_eq!(snapshot.source_bytes, 1536);
    assert_eq!(snapshot.parameters_bytes, 64);
    assert!(snapshot.has_source_journal);
}

#[test]
fn completed_unretired_source_still_blocks_new_source() {
    let source = CopyFragmentReceipt::new(CopyDomain::EnvironmentSource, 256, 0..16);
    source.completed();
    let mut snapshot = EnvironmentReplaySnapshot::default();
    snapshot.add_receipt(&source);
    assert!(snapshot.has_source_journal);
    assert_eq!(snapshot.source_bytes, 256);
}

#[test]
fn metadata_sum_overflow_is_safe_early_refusal_not_wrapped_small() {
    let mut snapshot = EnvironmentReplaySnapshot::default();
    for bytes in [u64::MAX, 256] {
        snapshot.add_receipt(&CopyFragmentReceipt::new(
            CopyDomain::EnvironmentSource,
            bytes,
            0..16,
        ));
        snapshot.add_receipt(&CopyFragmentReceipt::new(
            CopyDomain::EnvironmentParameters,
            bytes,
            0..64,
        ));
    }
    assert_eq!(snapshot.source_bytes, u64::MAX);
    assert_eq!(snapshot.parameters_bytes, u64::MAX);
}

#[test]
fn params_alone_never_block_source_rows() {
    let mut snapshot = EnvironmentReplaySnapshot::default();
    snapshot.add_receipt(&CopyFragmentReceipt::new(
        CopyDomain::EnvironmentParameters,
        64,
        0..64,
    ));
    assert!(!snapshot.has_source_journal);
    assert_eq!(snapshot.source_bytes, 0);
    assert_eq!(snapshot.parameters_bytes, 64);
}
