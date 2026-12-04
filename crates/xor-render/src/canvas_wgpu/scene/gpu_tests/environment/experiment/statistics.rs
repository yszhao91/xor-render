//! 固定16对次序统计；区间覆盖条件未实证，不筛失败帧、不把独立P50相除。
use super::*;
use sampling::Sample;

pub(super) fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    Some(if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) * 0.5
    } else {
        sorted[mid]
    })
}

fn p95(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[(95 * sorted.len()).div_ceil(100) - 1]
}

fn distribution(values: &[f64]) -> serde_json::Value {
    if values.len() != 16 || values.iter().any(|v| !v.is_finite()) {
        return serde_json::json!({"status":"INCOMPLETE_PREDETERMINED_16_PAIRS","values":values});
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    serde_json::json!({"n":16,"values":values,"median":median(values),"conditional_interval":[sorted[3],sorted[12]],
        "binomial_model_coverage":0.978729248046875_f64,"conditional_interval_only":true,
        "assumptions_not_verified":true,"order_statistics_1_based":[4,13],
        "requires_independent_pairs_same_distribution":true})
}

fn ready(sample: &Sample, cpu: bool) -> Option<f64> {
    if sample.ready.len() != 32 {
        return None;
    }
    let values: Option<Vec<_>> = sample
        .ready
        .iter()
        .map(|frame| {
            let frame = frame.as_ref()?;
            if cpu {
                Some(frame.render_cpu_ns as f64)
            } else {
                contracts::whole_ms(frame)
            }
        })
        .collect();
    median(&values?)
}

pub(super) fn pair(a: &Sample, b: &Sample) -> serde_json::Value {
    let (serial, coop) = if a.lanes == 1 { (a, b) } else { (b, a) };
    let same_contract = serial.lanes == 1
        && coop.lanes == 64
        && serial.source_width == coop.source_width
        && serial.reuse_ready_dfg == coop.reuse_ready_dfg
        && serial.env_stage_instrumentation == coop.env_stage_instrumentation
        && serial
            .cook
            .as_ref()
            .zip(coop.cook.as_ref())
            .is_some_and(|(a, b)| contracts::same_work(a, b));
    let cook1 = serial.cook.as_ref().and_then(contracts::parent_ms);
    let cook64 = coop.cook.as_ref().and_then(contracts::parent_ms);
    let ratio = |numerator: Option<f64>, denominator: Option<f64>| {
        numerator
            .zip(denominator)
            .and_then(|(n, d)| (n.is_finite() && d.is_finite() && d > 0.0).then_some(n / d - 1.0))
    };
    let benefit = cook64
        .zip(cook1)
        .and_then(|(c, s)| (s > 0.0).then_some(1.0 - c / s));
    let render1 = serial.cook.as_ref().map(|f| f.render_cpu_ns as f64);
    let render64 = coop.cook.as_ref().map(|f| f.render_cpu_ns as f64);
    serde_json::json!({"serial_label":serial.label,"coop_label":coop.label,"cook1_ms":cook1,"cook64_ms":cook64,
        "paired_cook_benefit":benefit,"paired_render_CPU_regression":ratio(render64,render1),
        "paired_Ready32_CPU_median_regression":ratio(ready(coop,true),ready(serial,true)),
        "paired_Ready32_GPU_median_regression":ratio(ready(coop,false),ready(serial,false)),
        "serial_valid":serial.failures.is_empty(),"coop_valid":coop.failures.is_empty(),
        "same_actual_work_budget_upload_contract":same_contract,
        "same_payload":true,"same_actual_device":true})
}

pub(super) fn group(pairs: &[serde_json::Value]) -> serde_json::Value {
    let fields = [
        "paired_cook_benefit",
        "paired_render_CPU_regression",
        "paired_Ready32_CPU_median_regression",
        "paired_Ready32_GPU_median_regression",
    ];
    let rows: Vec<Option<Vec<f64>>> = fields
        .iter()
        .map(|field| pairs.iter().map(|p| p[*field].as_f64()).collect())
        .collect();
    let cook1: Option<Vec<f64>> = pairs.iter().map(|p| p["cook1_ms"].as_f64()).collect();
    let cook64: Option<Vec<f64>> = pairs.iter().map(|p| p["cook64_ms"].as_f64()).collect();
    let valid = pairs.len() == 16
        && pairs
            .iter()
            .all(|p| p["serial_valid"] == true && p["coop_valid"] == true)
        && pairs
            .iter()
            .all(|p| p["same_actual_work_budget_upload_contract"] == true)
        && rows.iter().all(Option::is_some)
        && cook1.is_some()
        && cook64.is_some();
    let distributions:Vec<_>=fields.into_iter().zip(&rows).map(|(name,values)| {
        serde_json::json!({"field":name,"statistics":if valid {values.as_ref().map(|v|distribution(v))}else{None},
            "raw_values":values,"missing_values":values.is_none()})
    }).collect();
    let explicit_regression: Option<bool> = valid.then(|| {
        rows.iter().skip(1).any(|values| {
            let mut values = values.as_ref().unwrap().clone();
            values.sort_by(f64::total_cmp);
            values[3] > 0.0
        })
    });
    let benefit_p50 = rows[0].as_ref().filter(|_| valid).and_then(|v| median(v));
    let p95_1 = cook1.as_ref().filter(|_| valid).map(|v| p95(v));
    let p95_64 = cook64.as_ref().filter(|_| valid).map(|v| p95(v));
    serde_json::json!({"pairs":pairs,"all_predetermined_pairs_valid":valid,"distributions":distributions,
        "paired_cook_benefit_P50":benefit_p50,"serial_cook_P95_nearest_rank_ms":p95_1,
        "coop_cook_P95_nearest_rank_ms":p95_64,"CPU_or_Ready_conditional_clear_regression":explicit_regression,
        "candidate_cost_gate":if valid {Some(benefit_p50.unwrap()>=0.10 && p95_64.unwrap()<=p95_1.unwrap()*1.05 && explicit_regression==Some(false))}else{None},
        "product_default":"Auto64WhenCookSupportedElseSerial","automatic_deployment":false,"FPS":null,
        "requires_external_all_quality_budget_lifetime_gates":true,
        "conditional_interval":true,"assumptions_not_verified":true})
}

#[test]
fn predefined_abba_pair_statistics_keep_pairing_and_conditional_interval() {
    let values: Vec<_> = (1..=16).map(f64::from).collect();
    assert_eq!(median(&values), Some(8.5));
    assert_eq!(p95(&values), 16.0);
    let report = distribution(&values);
    assert_eq!(
        report["conditional_interval"],
        serde_json::json!([4.0, 13.0])
    );
    assert_eq!(report["assumptions_not_verified"], true);
    assert!(median(&[f64::NAN]).is_none());
    assert_eq!(group(&[])["candidate_cost_gate"], serde_json::Value::Null);
    assert_eq!(group(&[])["automatic_deployment"], false);
}
