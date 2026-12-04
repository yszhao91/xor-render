use super::{super::*, support::*};
use std::sync::atomic::Ordering;

fn capacities(input: &EnvironmentPrepareRequest) -> (u64, u64) {
    let h = input.context.header_allowance_bytes().unwrap();
    let k = memory::HostMemory::identity_bytes(&input.asset_key).unwrap();
    let f = std::fs::metadata(&input.path).unwrap().len();
    (
        memory::HostMemory::preparation_bytes(32, f, h, k).unwrap(),
        memory::HostMemory::resident_bytes(32, h, k).unwrap(),
    )
}

#[test]
fn original_48n_peak_plus_actual_bounded_key_one_byte_short_rejects_before_decode() {
    let mut input = request(1);
    input.asset_key.namespace = "n".repeat(4096);
    input.asset_key.key = "k".repeat(4096);
    let (peak, _) = capacities(&input);
    let mut harness = Harness::new(ENVIRONMENT_PREPARATION_CONTROL_BYTES + peak - 1);
    harness.service.request(input).unwrap();
    wait(|| match harness.service.pump() {
        EnvironmentPreparationPoll::Failed {
            error: EnvironmentPreparationError::HostLimit { required_bytes, .. },
            ..
        } => {
            assert_eq!(required_bytes, ENVIRONMENT_PREPARATION_CONTROL_BYTES + peak);
            true
        }
        EnvironmentPreparationPoll::Prepared(_) => panic!("差1B不能放行"),
        _ => false,
    });
    assert_eq!(
        harness
            .service
            .diagnostics()
            .last_timings
            .as_ref()
            .unwrap()
            .decode_us,
        0.0
    );
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        ENVIRONMENT_PREPARATION_CONTROL_BYTES
    );
    harness.drain();
}

#[test]
fn deferred_attempt_does_not_reprobe_from_own_header_refund_then_real_retirement_retries() {
    let input = request(1);
    let (peak, resident) = capacities(&input);
    let mut harness = Harness::new(ENVIRONMENT_PREPARATION_CONTROL_BYTES + peak + resident - 1);
    harness.service.request(input).unwrap();
    let old = harness.result();
    let next = harness.service.request(request(2)).unwrap();
    let mut deferred_events = 0;
    wait(|| match harness.service.pump() {
        EnvironmentPreparationPoll::Deferred {
            reason: EnvironmentPreparationDeferReason::CpuResident,
            ..
        } => {
            deferred_events += 1;
            true
        }
        EnvironmentPreparationPoll::Failed { error, .. } => panic!("活旧源不足应Deferred: {error}"),
        _ => false,
    });
    let actual_used = harness.service.diagnostics().tracked_live_bytes;
    for _ in 0..128 {
        if matches!(
            harness.service.pump(),
            EnvironmentPreparationPoll::Deferred { .. }
        ) {
            deferred_events += 1;
        }
    }
    assert_eq!(deferred_events, 1);
    assert_eq!(next.0.attempts.load(Ordering::Acquire), 1);
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        actual_used
    );
    drop(old);
    let ready = harness.result();
    assert_eq!(ready.asset.revision(), 2);
    assert_eq!(ready.timings.attempt, 2);
    drop(ready);
    harness.drain();
}

#[test]
fn missing_executor_is_typed_error_not_implicit_new_thread_pool() {
    let pool: std::sync::Arc<dyn xor_job::JobExecutor> =
        std::sync::Arc::new(xor_job::JobSystem::new(1));
    let mut service =
        EnvironmentPreparationService::new(pool.clone(), EnvironmentPreparationConfig::default())
            .unwrap();
    drop(pool); // 这里只是测试关闭组合根，服务不得隐式保最后pool强引用或再建线程。
    service.request(request(1)).unwrap();
    assert!(matches!(
        service.pump(),
        EnvironmentPreparationPoll::Failed {
            error: EnvironmentPreparationError::JobSystemUnavailable,
            ..
        }
    ));
    service.close();
    drop(service.pump());
    assert!(!service.is_pending());
}
