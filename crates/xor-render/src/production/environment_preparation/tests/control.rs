use super::{super::*, support::*};

#[test]
fn external_handles_enforce_64_owner_limit_and_refund_only_at_last_drop() {
    let mut harness = Harness::new(1024 * 1024);
    let mut handles = Vec::new();
    for revision in 0..u64::from(ENVIRONMENT_PREPARATION_MAX_OWNERS) {
        handles.push(harness.service.request(request(revision)).unwrap());
    }
    assert_eq!(harness.service.diagnostics().control_owner_count, 64);
    assert!(matches!(
        harness.service.request(request(65)),
        Err(EnvironmentPreparationError::OwnerLimit)
    ));
    assert!(harness.service.is_latest(handles.last().unwrap()));
    let last = handles.last().unwrap().clone();
    drop(handles);
    assert_eq!(harness.service.diagnostics().control_owner_count, 1);
    assert!(harness.service.is_latest(&last));
    harness.drain();
    assert_eq!(harness.service.diagnostics().control_owner_count, 1);
    drop(last);
    assert_eq!(harness.service.diagnostics().control_owner_count, 0);
    assert_eq!(
        harness.service.diagnostics().control_live_bytes,
        config::CONTROL_BASELINE_BYTES
    );
}

#[test]
fn large_bounded_keys_fill_control_bytes_before_owner_count_and_rejection_preserves_latest() {
    let mut harness = Harness::new(1024 * 1024);
    let mut handles = Vec::new();
    loop {
        let mut input = request(handles.len() as u64);
        input.asset_key.namespace = "n".repeat(4096);
        input.asset_key.key = "k".repeat(4096);
        match harness.service.request(input) {
            Ok(handle) => handles.push(handle),
            Err(EnvironmentPreparationError::ControlLimit { .. }) => break,
            other => panic!("预期控制容量拒绝: {other:?}"),
        }
        assert!(handles.len() < 64);
    }
    assert!(harness.service.is_latest(handles.last().unwrap()));
    assert!(harness.service.diagnostics().control_live_bytes <= 65536);
    drop(handles);
    harness.drain();
}

#[test]
fn invalid_request_and_foreign_scope_do_not_cancel_current_work() {
    let mut first = Harness::new(1024 * 1024);
    let mut second = Harness::new(1024 * 1024);
    let current = first.service.request(request(1)).unwrap();
    let foreign = second.service.request(request(1)).unwrap();
    assert!(!first.service.cancel(&foreign));
    let mut invalid = request(2);
    invalid.asset_key.key = String::with_capacity(4097);
    invalid.asset_key.key.push('x');
    assert!(matches!(
        first.service.request(invalid),
        Err(EnvironmentPreparationError::InvalidRequest(_))
    ));
    assert!(first.service.is_latest(&current));
    assert!(!current.cancel_requested());
    assert_eq!(first.service.diagnostics().submitted_jobs, 0);
    first.drain();
    second.drain();
}

#[test]
fn generation_exhaustion_does_not_overwrite_or_cancel_latest_request() {
    let mut harness = Harness::new(1024 * 1024);
    let current = harness.service.request(request(1)).unwrap();
    harness.service.next_generation = u64::MAX;
    assert!(matches!(
        harness.service.request(request(2)),
        Err(EnvironmentPreparationError::GenerationExhausted)
    ));
    assert!(harness.service.is_latest(&current));
    harness.drain();
}

#[test]
fn service_drop_after_drain_keeps_control_charge_until_last_external_handle_drop() {
    let pool: std::sync::Arc<dyn xor_job::JobExecutor> =
        std::sync::Arc::new(xor_job::JobSystem::new(1));
    let mut service =
        EnvironmentPreparationService::new(pool.clone(), EnvironmentPreparationConfig::default())
            .unwrap();
    let memory = service.memory.clone();
    let handle = service.request(request(1)).unwrap();
    service.close();
    drop(service.pump());
    assert!(!service.is_pending());
    drop(service);
    assert_eq!(memory.used_bytes(), ENVIRONMENT_PREPARATION_CONTROL_BYTES);
    drop(handle);
    assert_eq!(memory.used_bytes(), 0);
    drop(pool);
}
