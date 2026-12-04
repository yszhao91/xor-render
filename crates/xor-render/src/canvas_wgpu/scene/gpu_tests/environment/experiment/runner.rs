//! 初始AB与固定8ABBA均保留；全原始timing/容量先落盘，再判查询/生命周期合同。
use super::*;

fn save(label: &str, value: &serde_json::Value) {
    super::super::super::image::save(label, "json", &serde_json::to_vec_pretty(value).unwrap());
    eprintln!("E37 saved {label}");
}

pub(super) fn run() {
    let (device, queue) = device(true);
    let fixture1 = fixture::Fixture::new(1024);
    let fixture4 = fixture::Fixture::new(4096);
    let mut failures = Vec::new();
    let mut seeds = Vec::new();
    for lanes in [1, 64] {
        let label = format!("e37-first-process-AB-lanes{lanes}");
        let sample = sampling::sample(&fixture1, &device, &queue, lanes, false, true, &label);
        failures.extend(sample.failures.iter().map(|s| format!("{label} {s}")));
        save(&label, &serde_json::to_value(&sample).unwrap());
        seeds.push(serde_json::json!({"label":label,"lanes":lanes,"failures":sample.failures}));
    }
    let mut groups = Vec::new();
    for fixture in [&fixture1, &fixture4] {
        for reuse in [false, true] {
            for stages in [true, false] {
                let group_label = format!("e37-w{}-reuse{reuse}-stages{stages}", fixture.width);
                let mut pairs = Vec::new();
                for block in 0..8 {
                    let mut previous = None;
                    for (slot, lanes) in [1, 64, 64, 1].into_iter().enumerate() {
                        let label = format!("{group_label}-block{block}-slot{slot}-lanes{lanes}");
                        let sample = sampling::sample(
                            fixture, &device, &queue, lanes, reuse, stages, &label,
                        );
                        failures.extend(sample.failures.iter().map(|s| format!("{label} {s}")));
                        save(&label, &serde_json::to_value(&sample).unwrap());
                        if let Some(first) = previous.take() {
                            let pair = statistics::pair(&first, &sample);
                            if pair["same_actual_work_budget_upload_contract"] != true {
                                failures.push(format!(
                                    "{}与{}实际工作/预算/上传合同不匹配",
                                    first.label, sample.label
                                ));
                            }
                            pairs.push(pair);
                        } else {
                            previous = Some(sample);
                        }
                    }
                }
                let statistics = statistics::group(&pairs);
                let report = serde_json::json!({"label":group_label,"width":fixture.width,
                    "scenario":if reuse {"same_payload_revision_update_ReadyDFG"}else{"fresh_state_new_DFG"},
                    "env_stage_instrumentation":stages,"statistics":statistics,
                    "source1_revision":fixture.first.environments[0].revision(),
                    "source2_revision":fixture.updated.environments[0].revision(),
                    "content_id":fixture.first.environments[0].content_id(),
                    "source_identity_equal_payload":true,"source_changed_pixels":false,
                    "objects":fixture.scene.objects.len(),"view_extent":[256,256],"display":"Shaded",
                    "gpu_visibility":false,"shadow":"Disabled","bloom":false,
                    "scene_mesh_assets":fixture.first.meshes.len(),"material_assets":fixture.first.materials.len(),
                    "geometry":"10000 visible plane instances; geometry differs from prior production baseline mesh",
                    "prepared_fixture_cpu_ns":fixture.preparation_ns,
                    "fixture_source":"analytic Gaussian sigma=.06; not R16 direction-gray .hdr importer",
                    "ordering":"initial AB, then 8 ABBA blocks with two adjacent pairs each",
                    "clock_locked":false,"other_load_controlled":false,"driver_cache_history":"initial AB and subsequent same-process fresh PSO objects",
                    "conditional_interval":true,"assumptions_not_verified":true,"FPS":null});
                save(&format!("{group_label}-group"), &report);
                groups.push(report);
            }
        }
    }
    let report = serde_json::json!({"experiment":"E37_SAME_EXE_SAME_CAPS_ABBA","actual_limits":format!("{:?}",device.limits()),
        "seed_AB":seeds,"groups":groups,"failures":failures,"formal_pairs_per_group":16,
        "ready_frames_per_sample":32,"predetermined_group_count":8,"predetermined_formal_sample_count":256,
        "formal_Ready_frames":8192,"no_failed_sample_filtering":true,
        "source_preparation_excluded_from_render_input_times":true,"logic_capacity_not_vram":true,
        "product_default":"Auto64WhenCookSupportedElseSerial","automatic_deployment":false,"FPS":null});
    save("e37-diffuse-abba-summary", &report);
    assert!(
        failures.is_empty(),
        "E37实际查询/Ready/模式/退款合同失败={failures:?}"
    );
}
