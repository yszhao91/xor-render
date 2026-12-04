//! 160个预定操作全部落盘；独立原E oracle放在所有受测GPU操作之后。
use super::{
    model::{Pacing, Variant},
    *,
};

pub(super) fn run() {
    assert!(
        std::env::var_os("XOR_RENDER_EVIDENCE_DIR").is_some(),
        "提交诊断必须保留正式原件目录"
    );
    assert!(
        matches!(
            std::env::var("XOR_RENDER_TEST_BACKEND").as_deref(),
            Ok("dx12" | "vulkan")
        ),
        "必须指定实际后端并保留adapter日志"
    );
    let (device, queue) = device(true);
    let fixture = DfgSubmissionSentinel::new(&device).expect("实际Device须支持原DFG2stripe");
    let budget = fixture.budget();
    let recipes = fixture.recipe_snapshot();
    let current_capacity_bytes = budget.used_bytes();
    let mut pool = FrameUploadPool::new(&device, 256 * 1024 * 1024, 8);
    let mut measured = Vec::with_capacity(160);
    let mut actual_bytes = Vec::with_capacity(160);
    let mut sample_index = Vec::with_capacity(160);
    let mut group_records = Vec::with_capacity(4);
    let mut failures = Vec::new();
    evidence::json(
        "e39-dfg-sentinel-plan",
        &serde_json::json!({
            "schema":"E39_DFG_SUBMISSION_SENTINEL_R1","recipes":recipes,
            "actual_limits":format!("{:?}",device.limits()),"actual_features":format!("{:?}",device.features()),
            "actual_adapter_metadata":"原runtime_support::device(true) adapter日志及root宿主context",
            "actual_timestamp_period_ns":queue.get_timestamp_period(),
            "logical_capacity_bytes":current_capacity_bytes,"logical_budget_bytes":budget.limit_bytes(),
            "full_original_slab_and_dynamic_offsets":true,"standalone_dfg_not_full_canvas":true,
            "formal_samples":128,"warmup_samples":32,"formal_pairs":64,"operations":160,
            "total_evaluations_per_operation":8_388_608,"stripe_evaluations":4_194_304,
            "pipeline_preparation_outside_measurement":true,"oracle_after_all_gpu_operations":true,
            "warmup_blocks":2,"formal_blocks":8,"FPS":null,
        }),
    );
    for stages in [true, false] {
        for pacing in [Pacing::BackToBack, Pacing::Paced] {
            let group_start = measured.len();
            let group = format!("e39-dfg-sentinel-on{stages}-{pacing:?}");
            let mut labels = Vec::with_capacity(40);
            for block in 0..10 {
                for (slot, variant) in [
                    Variant::OneSubmission,
                    Variant::TwoSubmissions,
                    Variant::TwoSubmissions,
                    Variant::OneSubmission,
                ]
                .into_iter()
                .enumerate()
                {
                    let label = format!("{group}-block{block}-slot{slot}-{variant:?}");
                    let (mut observation, bytes) = sample::record(sample::Inputs {
                        fixture: &fixture,
                        pool: &mut pool,
                        device: &device,
                        queue: &queue,
                        block,
                        slot,
                        variant,
                        pacing,
                        stages,
                        label: label.clone(),
                    });
                    for submission in &mut observation.submissions {
                        for raw in &submission.raw_queries {
                            let raw_label = format!(
                                "{label}-submit{}-slot{}",
                                submission.ordinal, raw.slot_index
                            );
                            let ticks =
                                evidence::save(&raw_label, "timestamps.u64le", &raw.query_bytes);
                            let mapping = evidence::json(&format!("{raw_label}-mapping"), raw);
                            submission
                                .raw_attachments
                                .push(model::RawQueryAttachment { ticks, mapping });
                        }
                    }
                    let contract_errors = validation::submission_contract(&observation);
                    observation.failures.extend(contract_errors);
                    let raw_errors = raw::validate(&observation);
                    observation.failures.extend(raw_errors);
                    failures.extend(observation.failures.iter().map(|s| format!("{label} {s}")));
                    // 不在循环中assert：即使失败仍保留后续所有预定位置和实际原件。
                    sample_index.push(evidence::json(&label, &observation));
                    labels.push(label);
                    measured.push(observation);
                    actual_bytes.push(bytes);
                }
            }
            let group_samples = &measured[group_start..];
            let stats = statistics::group(group_samples);
            let record = serde_json::json!({
                "label":group,"environment_stage_timing":stages,"pacing":pacing,
                "labels_in_actual_order":labels,"statistics":stats,
                "a_actual_submissions":1,"b_actual_submissions":2,
                "all_formal_samples_included":true,"original_cost_gate_not_replaced":true,
            });
            group_records.push(evidence::json(&format!("{group}-group"), &record));
        }
    }
    drop(pool);
    drop(fixture);
    let final_refund_bytes = budget.used_bytes();
    if final_refund_bytes != 0 {
        failures.push(format!("最后实际LUT/slab owner仍收费{final_refund_bytes}"));
    }
    // 首次同Device A是bit稳定性参照，独立f64参考仍由原冻结oracle生成。
    let same_device_a = actual_bytes.first().and_then(Option::as_deref);
    let original_reference = validation::save_reference();
    for (observation, bytes) in measured.iter().zip(&actual_bytes) {
        failures.extend(
            validation::evaluate(
                observation,
                bytes.as_deref(),
                same_device_a,
                &original_reference,
            )
            .into_iter()
            .map(|s| format!("{} {s}", observation.label)),
        );
    }
    evidence::json(
        "e39-dfg-sentinel-summary",
        &serde_json::json!({
            "schema":"E39_DFG_SUBMISSION_SENTINEL_R1","groups":group_records,
            "original_sample_sha_index":sample_index,"original_reference":original_reference,
            "operations":measured.len(),"formal_samples":measured.iter().filter(|s|s.formal).count(),
            "warmup_samples":measured.iter().filter(|s|!s.formal).count(),"formal_pairs":64,
            "final_refund_bytes":final_refund_bytes,"failures":failures,
            "clock_locked":false,"driver_cache_cleared":false,"other_load_controlled":false,
            "same_device_psos_slab_lut_reused":true,"native_gpu_model_from_adapter_log":true,
            "standalone_dfg_submission_boundary_only":true,"whole_canvas_cause_proven":false,
            "old_cost_failures_preserved":true,"deployment_or_quota_change":false,"FPS":null,
        }),
    );
    assert!(
        failures.is_empty(),
        "提交诊断完成/原E数值门失败={failures:?}"
    );
}
