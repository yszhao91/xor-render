//! 32相邻配对保留方向；收益描述不设事后阈值，不混合冷帧和稳定帧。
use super::*;

pub(super) fn distribution(values: &[f64]) -> serde_json::Value {
    if values.is_empty() || values.iter().any(|v| !v.is_finite()) {
        return serde_json::json!({"status":"INCOMPLETE_OR_NONFINITE","raw_values":values});
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    let median = if n.is_multiple_of(2) {
        (sorted[n / 2 - 1] + sorted[n / 2]) * 0.5
    } else {
        sorted[n / 2]
    };
    serde_json::json!({"n":n,"raw_values":values,"P50":median,
        "P95_nearest_rank":sorted[(95*n).div_ceil(100)-1],"maximum":sorted[n-1],
        "conditional_interval":if n == 32 {Some([sorted[9],sorted[22]])}else{None},
        "conditional_binomial_coverage":if n == 32 {Some(0.9799383929930627_f64)}else{None},
        "interval_assumptions_not_verified":true})
}

fn median(values: &[f64]) -> Option<f64> {
    distribution(values)["P50"].as_f64()
}

fn frame_metric(frame: &model::Frame, name: &str) -> Option<f64> {
    match name {
        "render_cpu_ns" => Some(frame.render_cpu_ns as f64),
        "scene_prepare_ns" => frame
            .diagnostics
            .preparation
            .recorded
            .then_some(frame.diagnostics.preparation.scene_resources_cpu_ns as f64),
        "render_gpu_ms" => contracts::whole(frame),
        "upload_to_render_gpu_ms" => contracts::joined(frame),
        "hdr_raster_gpu_ms" => contracts::pass(frame, ProductionPass::HdrForward),
        _ => None,
    }
}

fn stable_metric(sample: &model::Sample, name: &str) -> Option<f64> {
    if sample.stable.len() != model::STABLE {
        return None;
    }
    let values: Option<Vec<_>> = sample
        .stable
        .iter()
        .map(|f| frame_metric(f.frame.as_ref()?, name))
        .collect();
    median(&values?)
}

fn ratio(on: Option<f64>, off: Option<f64>) -> Option<f64> {
    on.zip(off).and_then(|(on, off)| {
        (on.is_finite() && off.is_finite() && off > 0.0).then_some(on / off - 1.0)
    })
}

pub(super) fn pair(first: &model::Sample, second: &model::Sample) -> serde_json::Value {
    let (off, on) = if first.lod_enabled {
        (second, first)
    } else {
        (first, second)
    };
    let valid = first.failures.is_empty()
        && second.failures.is_empty()
        && first.block == second.block
        && first.slot.is_multiple_of(2)
        && second.slot == first.slot + 1
        && first.lod_enabled != second.lod_enabled
        && first.fixture_identity == second.fixture_identity
        && first.case.label == second.case.label
        && first.timestamps_requested == second.timestamps_requested;
    let mut metrics = Vec::new();
    for name in [
        "render_cpu_ns",
        "scene_prepare_ns",
        "render_gpu_ms",
        "upload_to_render_gpu_ms",
        "hdr_raster_gpu_ms",
    ] {
        let a = stable_metric(off, name);
        let b = stable_metric(on, name);
        metrics.push(
            serde_json::json!({"name":name,"off_stable8_P50":a,"on_stable8_P50":b,
            "on_minus_off":a.zip(b).map(|(a,b)|b-a),"paired_relative_on_minus_off":ratio(b,a)}),
        );
    }
    let cold_cpu = |s: &model::Sample| s.cold.frame.as_ref().map(|f| f.render_cpu_ns as f64);
    serde_json::json!({"first_label":first.label,"second_label":second.label,"off_label":off.label,
        "on_label":on.label,"valid":valid,"cold_off_render_cpu_ns":cold_cpu(off),
        "cold_on_render_cpu_ns":cold_cpu(on),"cold_relative_on_minus_off":ratio(cold_cpu(on),cold_cpu(off)),
        "cold_off_render_gpu_ms":off.cold.frame.as_ref().and_then(contracts::whole),
        "cold_on_render_gpu_ms":on.cold.frame.as_ref().and_then(contracts::whole),
        "off_constructor_cpu_ns":off.constructor_cpu_ns,"on_constructor_cpu_ns":on.constructor_cpu_ns,
        "off_input_cpu_ns":off.input_cpu_ns,"on_input_cpu_ns":on.input_cpu_ns,"metrics":metrics,
        "off_submitted_indices":off.geometry.as_ref().map(|g|g.submitted_indices),
        "on_submitted_indices":on.geometry.as_ref().map(|g|g.submitted_indices)})
}

pub(super) fn group(pairs: &[serde_json::Value], timestamps: bool) -> serde_json::Value {
    let valid = pairs.len() == 32 && pairs.iter().all(|p| p["valid"] == true);
    let fields = [
        "render_cpu_ns",
        "scene_prepare_ns",
        "render_gpu_ms",
        "upload_to_render_gpu_ms",
        "hdr_raster_gpu_ms",
    ];
    let metrics: Vec<_> = fields.into_iter().enumerate().map(|(index,name)| {
        let values: Option<Vec<f64>> = pairs.iter().map(|p| p["metrics"][index]["paired_relative_on_minus_off"].as_f64()).collect();
        let off: Option<Vec<f64>> = pairs.iter().map(|p|p["metrics"][index]["off_stable8_P50"].as_f64()).collect();
        let on: Option<Vec<f64>> = pairs.iter().map(|p|p["metrics"][index]["on_stable8_P50"].as_f64()).collect();
        serde_json::json!({"name":name,"paired_relative_on_minus_off":values.as_ref().filter(|_|valid).map(|v|distribution(v)),
            "off_run_median_distribution":off.as_ref().filter(|_|valid).map(|v|distribution(v)),
            "on_run_median_distribution":on.as_ref().filter(|_|valid).map(|v|distribution(v)),
            "raw_values":values,"status":if values.is_some() && valid {"MEASURED"}else{"UNMEASURED_OR_INVALID"}})
    }).collect();
    serde_json::json!({"pairs":pairs,"all_32_pairs_correct":valid,"metrics":metrics,
        "GPU_requested":timestamps,"cost_gate":null,"same_quality_preflight_required":true,
        "automatic_default_change":false,"FPS":null,"physical_VRAM":null,
        "negative_regression_is_improvement":true,"independence_and_stationarity_not_verified":true})
}

#[test]
fn fixed_pair_statistics_keep_nearest_rank_and_missing_query() {
    let values: Vec<_> = (1..=32).map(f64::from).collect();
    let d = distribution(&values);
    assert_eq!(d["P50"], 16.5);
    assert_eq!(d["P95_nearest_rank"], 31.0);
    assert_eq!(d["conditional_interval"], serde_json::json!([10.0, 23.0]));
    assert_eq!(ratio(Some(0.0), Some(0.0)), None);
    assert_eq!(group(&[], true)["all_32_pairs_correct"], false);
}
