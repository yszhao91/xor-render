use super::{super::*, support::*};
use crate::production::RenderEnvironmentAsset;
use xor_asset::EnvironmentImporter;

#[test]
fn real_worker_matches_sync_original_pixels_half_hash_and_metadata() {
    let request = request(7);
    let payload =
        EnvironmentImporter::load_payload(&request.path, &request.settings, &request.context)
            .unwrap();
    let expected = RenderEnvironmentAsset::from_payload("service", "fixture", 7, payload).unwrap();
    let mut harness = Harness::new(1024 * 1024);
    let main_thread = format!("{:?}", std::thread::current().id());
    harness.service.request(request).unwrap();
    let result = harness.result();
    assert_ne!(result.timings.worker_thread_id, main_thread);
    assert_eq!(result.timings.attempt, 1);
    assert_eq!(result.asset.content_id(), expected.content_id());
    assert_eq!(result.asset.rgba16f_le(), expected.rgba16f_le());
    for (actual, expected) in result.asset.rgba32f().iter().zip(expected.rgba32f()) {
        assert_eq!(actual.map(f32::to_bits), expected.map(f32::to_bits));
    }
    assert_eq!(result.asset.metadata(), expected.metadata());
    assert_eq!(result.asset.quantization(), expected.quantization());
    assert_eq!(result.asset.revision(), 7);
    assert!(harness.service.is_latest(&result.handle));
    assert!(
        result.timings.worker_total_us
            >= result.timings.probe_us + result.timings.decode_us + result.timings.ctor_us
    );
    assert_eq!(harness.service.diagnostics().completed_jobs, 1);
    drop(result);
    harness.drain();
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        ENVIRONMENT_PREPARATION_CONTROL_BYTES
    );
}

#[test]
fn malformed_file_failure_never_returns_partial_asset_and_retries_new_request() {
    let mut harness = Harness::new(1024 * 1024);
    let mut missing = request(1);
    missing.path = fixture().with_extension("hdr.does-not-exist");
    harness.service.request(missing).unwrap();
    let mut failed = false;
    wait(|| match harness.service.pump() {
        EnvironmentPreparationPoll::Failed {
            error: EnvironmentPreparationError::Import(_),
            ..
        } => {
            failed = true;
            true
        }
        EnvironmentPreparationPoll::Prepared(_) => panic!("不存在文件不能产生资产"),
        _ => false,
    });
    assert!(failed);
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        ENVIRONMENT_PREPARATION_CONTROL_BYTES
    );
    harness.service.request(request(2)).unwrap();
    drop(harness.result());
    harness.drain();
}

#[test]
fn catch_unwind_publishes_error_and_real_worker_releases_reservation() {
    let mut harness = Harness::new(1024 * 1024);
    let gate = Gate::new(EnvironmentPreparationStage::FileReadAndDecode, true);
    let handle = harness.service.request(request(1)).unwrap();
    attach(&handle, &gate);
    let mut failed = false;
    wait(|| match harness.service.pump() {
        EnvironmentPreparationPoll::Failed {
            error: EnvironmentPreparationError::WorkerPanicked,
            ..
        } => {
            failed = true;
            true
        }
        _ => false,
    });
    assert!(failed);
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        ENVIRONMENT_PREPARATION_CONTROL_BYTES
    );
    harness.service.request(request(2)).unwrap();
    drop(harness.result());
    harness.drain();
}

#[test]
fn worker_detail_storage_is_bounded_utf8_and_preserves_error_class() {
    let long = "源读取错误".repeat(1000);
    let outcome = failure::bounded(mailbox::WorkerOutcome::Failed(
        EnvironmentPreparationError::Import(xor_asset::EnvironmentImportError::Decode(long)),
    ));
    let mailbox::WorkerOutcome::Failed(EnvironmentPreparationError::Import(
        xor_asset::EnvironmentImportError::Decode(detail),
    )) = outcome
    else {
        panic!("错误类别必须保留");
    };
    assert!(detail.starts_with("源读取错误"));
    assert!(detail.ends_with("..."));
    assert!(detail.len() <= 512 && detail.capacity() <= 512);
}
