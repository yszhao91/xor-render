//! 原64epsilon32代数、精确缩放与原生正常数位码分域验收；旧RNE诊断完整保留。
use super::*;
use crate::canvas_wgpu::scene::gpu_tests::environment::capture::FragmentInputs;

pub(super) struct Acceptance {
    pub report: serde_json::Value,
    pub failures: Vec<String>,
}

pub(super) fn report(
    input: &FragmentInputs,
    base_expected: [f64; 3],
    half_diffuse: [f64; 4],
    half_prefilter: [f64; 4],
    production_half: [f64; 3],
    production_bits: [Option<u16>; 3],
) -> Acceptance {
    let base = input.base[..3].try_into().unwrap();
    let independently_expected = indirect(
        input.diffuse,
        input.prefilter,
        input.dfg,
        base,
        f64::from(input.metallic),
        f64::from(input.intensity),
    );
    let algebra_error: [f64; 3] =
        std::array::from_fn(|i| (input.indirect[i] - independently_expected[i]).abs());
    let original_fp32_term: [f64; 3] = std::array::from_fn(|i| {
        64.0 * f64::from(f32::EPSILON) * (input.prefilter[i] + input.diffuse[i]).max(1e-6)
    });
    let half_probe_fp32_term: [f64; 3] = std::array::from_fn(|i| {
        64.0 * f64::from(f32::EPSILON) * (half_prefilter[i] + half_diffuse[i]).max(1e-6)
    });
    let encode_difference: [f64; 3] =
        std::array::from_fn(|i| input.encoded[i] * 64.0 - input.indirect[i]);
    let base_difference: [f64; 3] = std::array::from_fn(|i| input.base[i] - base_expected[i]);
    let encoded_conversion: [serde_json::Value; 3] =
        std::array::from_fn(|i| quantization::report(input.encoded[i], production_half[i] / 64.0));
    let diffuse_conversion: [serde_json::Value; 3] =
        std::array::from_fn(|i| quantization::report(input.diffuse[i], half_diffuse[i]));
    let prefilter_conversion: [serde_json::Value; 3] =
        std::array::from_fn(|i| quantization::report(input.prefilter[i], half_prefilter[i]));
    let algebra_within: [bool; 3] =
        std::array::from_fn(|i| algebra_error[i] <= original_fp32_term[i]);
    let encoded_exact: [bool; 3] = std::array::from_fn(|i| encode_difference[i] == 0.0);
    let native: [native_format::Check; 3] = std::array::from_fn(|i| {
        native_format::check(
            Some([
                (independently_expected[i] - original_fp32_term[i]) / 64.0,
                (independently_expected[i] + original_fp32_term[i]) / 64.0,
            ]),
            production_bits[i],
        )
    });
    let mut failures = Vec::new();
    for i in 0..3 {
        if !algebra_within[i] {
            failures.push(format!(
                "axis{i} raw_indirect_error={} original_FP32_term={}",
                algebra_error[i], original_fp32_term[i]
            ));
        }
        if !encoded_exact[i] {
            failures.push(format!(
                "axis{i} raw_encoded_times64_difference={}",
                encode_difference[i]
            ));
        }
        if !native[i].passed {
            failures.push(format!(
                "axis{i} production16F_native_interval={}",
                native[i].report
            ));
        }
    }
    let native_reports = native.map(|n| n.report);
    let report = serde_json::json!({
        "actual_base32F":input.base,"actual_base_minus_fixture":base_difference,
        "actual_diffuse32F":input.diffuse,"actual_prefilter32F":input.prefilter,
        "actual_original_indirect32F":input.indirect,"actual_original_encode_hdr32F":input.encoded,
        "independent_f64_using_actual32F_samples":independently_expected,
        "raw_indirect_algebra_abs_error":algebra_error,"original_64epsilon32_term":original_fp32_term,
        "original_FP32_term_from_half_probes":half_probe_fp32_term,
        "algebra_within_original_FP32_term":algebra_within,
        "raw_encoded_times64_minus_raw_indirect":encode_difference,
        "raw_encoded_times64_exact":encoded_exact,
        "native_format_acceptance":native_reports,"strict_domain_failures":failures,
        "raw_encoded32F_to_production16F":encoded_conversion,
        "actual_diffuse32F_to_old_probe16F":diffuse_conversion,
        "actual_prefilter32F_to_old_probe16F":prefilter_conversion,
        "legacy_half_contract":"LEGACY_UNGUARANTEED_RNE_ASSUMPTION",
        "acceptance":if failures.is_empty(){"PASS"}else{"FAIL"},
    });
    Acceptance { report, failures }
}
