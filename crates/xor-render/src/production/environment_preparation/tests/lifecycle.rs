use super::{super::*, support::*};

#[test]
fn obsolete_running_is_still_unique_heavy_and_only_latest_descriptor_runs() {
    let mut harness = Harness::new(1024 * 1024);
    let gate = Gate::new(EnvironmentPreparationStage::Probe, false);
    let _release = ReleaseGate(gate.clone());
    let first = harness.service.request(request(1)).unwrap();
    attach(&first, &gate);
    drop(harness.service.pump());
    gate.wait_hit();
    let second = harness.service.request(request(2)).unwrap();
    let third = harness.service.request(request(3)).unwrap();
    for _ in 0..32 {
        drop(harness.service.pump());
    }
    assert!(first.cancel_requested());
    assert_eq!(second.stage(), EnvironmentPreparationStage::Cancelled);
    assert_eq!(harness.service.diagnostics().submitted_jobs, 1);
    assert!(harness.service.diagnostics().heavy_pending);
    gate.release();
    let result = harness.result();
    assert_eq!(result.asset.revision(), 3);
    assert!(harness.service.is_latest(&third));
    assert_eq!(harness.service.diagnostics().submitted_jobs, 2);
    drop(result);
    harness.drain();
}

#[test]
fn running_cancel_does_not_prematurely_refund_peak_or_publish_asset() {
    let mut harness = Harness::new(1024 * 1024);
    let gate = Gate::new(EnvironmentPreparationStage::AssetPreparation, false);
    let _release = ReleaseGate(gate.clone());
    let handle = harness.service.request(request(1)).unwrap();
    attach(&handle, &gate);
    drop(harness.service.pump());
    gate.wait_hit();
    let actual_peak = harness.service.diagnostics().tracked_live_bytes;
    assert!(actual_peak > ENVIRONMENT_PREPARATION_CONTROL_BYTES);
    assert!(harness.service.cancel(&handle));
    for _ in 0..16 {
        drop(harness.service.pump());
    }
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        actual_peak
    );
    assert!(harness.service.diagnostics().heavy_pending);
    gate.release();
    wait(|| {
        assert!(!matches!(
            harness.service.pump(),
            EnvironmentPreparationPoll::Prepared(_)
        ));
        !harness.service.diagnostics().heavy_pending
    });
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        ENVIRONMENT_PREPARATION_CONTROL_BYTES
    );
    harness.drain();
}

#[test]
fn service_close_cancels_queued_without_reading_missing_file() {
    let mut harness = Harness::new(1024 * 1024);
    let mut input = request(1);
    input.path = fixture().with_extension("not-read-after-close");
    let handle = harness.service.request(input).unwrap();
    harness.service.close();
    drop(harness.service.pump());
    assert_eq!(handle.stage(), EnvironmentPreparationStage::Cancelled);
    assert_eq!(harness.service.diagnostics().submitted_jobs, 0);
    assert!(!harness.service.is_pending());
    assert!(matches!(
        harness.service.request(request(2)),
        Err(EnvironmentPreparationError::ServiceClosed)
    ));
    harness.drain();
}

#[test]
fn last_external_clone_requires_real_retirement_before_host_refund() {
    let mut harness = Harness::new(1024 * 1024);
    harness.service.request(request(1)).unwrap();
    let result = harness.result();
    let external = result.asset.clone();
    let resident_live = harness.service.diagnostics().tracked_live_bytes;
    drop(result);
    for _ in 0..16 {
        drop(harness.service.pump());
    }
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        resident_live
    );
    assert_eq!(harness.service.diagnostics().tracked_source_count, 1);
    drop(external);
    assert!(harness.service.is_pending());
    wait(|| {
        drop(harness.service.pump());
        harness.service.diagnostics().tracked_source_count == 0
    });
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        ENVIRONMENT_PREPARATION_CONTROL_BYTES
    );
    harness.drain();
}
