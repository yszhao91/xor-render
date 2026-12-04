//! F原HDR参考仅调用冻结f64求积；自身未收敛保持OPEN，不能宣称物理模型偏差已确定。
use super::*;

pub(super) struct ReferenceInput {
    pub normal: [f64; 3],
    pub view: [f64; 3],
    pub reflection: [f64; 3],
    pub roughness: f64,
    pub base: [f64; 3],
    pub metallic: f64,
}

/// 解释门槛沿用C/A各1/4；两阶差是必要检查，不是严格数学误差上界。
fn radiance_converged(coarse: [f64; 3], fine: [f64; 3]) -> bool {
    coarse.into_iter().zip(fine).all(|(a, b)| {
        (a - b).abs() <= (b.abs() * gates::DIFFUSE_RELATIVE / 4.0).max(gates::ZERO_ABSOLUTE / 4.0)
    })
}

pub(super) fn report(raw: &oracle::Panorama, input: ReferenceInput) -> serde_json::Value {
    let ReferenceInput {
        normal,
        view,
        reflection,
        roughness,
        base,
        metallic,
    } = input;
    let no_v = oracle::dot(normal, view).clamp(0.0, 1.0);
    let f0 = base.map(|v| 0.04 * (1.0 - metallic) + v * metallic);
    let prefilter_coarse = oracle::prefilter(
        |n| raw.sample(n),
        reflection,
        roughness,
        oracle::Grid::COARSE,
    );
    let prefilter_fine =
        oracle::prefilter(|n| raw.sample(n), reflection, roughness, oracle::Grid::FINE);
    let full_coarse = oracle::full_specular(
        |n| raw.sample(n),
        normal,
        view,
        roughness,
        f0,
        oracle::Grid::COARSE,
    );
    let full_fine = oracle::full_specular(
        |n| raw.sample(n),
        normal,
        view,
        roughness,
        f0,
        oracle::Grid::FINE,
    );
    let dfg_coarse = oracle::dfg_at(no_v, roughness, oracle::Grid::COARSE);
    let dfg_fine = oracle::dfg_at(no_v, roughness, oracle::Grid::FINE);
    let dfg_delta: [f64; 2] = std::array::from_fn(|i| (dfg_coarse[i] - dfg_fine[i]).abs());
    let prefilter_delta: [f64; 3] =
        std::array::from_fn(|i| (prefilter_coarse[i] - prefilter_fine[i]).abs());
    let full_delta: [f64; 3] = std::array::from_fn(|i| (full_coarse[i] - full_fine[i]).abs());
    let checks = [
        dfg_delta.into_iter().all(|v| v <= 0.0025),
        radiance_converged(prefilter_coarse, prefilter_fine),
        radiance_converged(full_coarse, full_fine),
    ];
    let converged = checks.into_iter().all(|v| v);
    let split: [f64; 3] = std::array::from_fn(|i| {
        prefilter_fine[i] * (f0[i] * dfg_fine[0] + dfg_fine[1]).clamp(0.0, 1.0)
    });
    let raw_comparison: [f64; 3] = std::array::from_fn(|i| split[i] - full_fine[i]);
    serde_json::json!({
        "physics_reference_unit_normal":normal, "physics_reference_unit_view":view, "physics_reference_NoV":no_v,
        "coarse_directions":oracle::Grid::COARSE.directions(), "fine_directions":oracle::Grid::FINE.directions(),
        "original_prefilter_coarse":prefilter_coarse, "original_prefilter_fine":prefilter_fine,
        "prefilter_convergence_abs":prefilter_delta,
        "full_brdf_coarse":full_coarse, "full_brdf_fine":full_fine, "full_brdf_convergence_abs":full_delta,
        "independent_dfg_coarse":dfg_coarse, "independent_dfg_fine":dfg_fine, "dfg_convergence_abs":dfg_delta,
        "converged_dfg_prefilter_full":checks, "reference_converged":converged,
        "reference_status":if converged {"CONVERGED_NECESSARY_CHECKS"} else {"OPEN"},
        "reference_threshold_dfg_abs":0.0025, "reference_threshold_radiance_relative":gates::DIFFUSE_RELATIVE/4.0,
        "reference_threshold_radiance_low_abs":gates::ZERO_ABSOLUTE/4.0,
        "independent_split_specular":split, "raw_fine_split_minus_full_comparison":raw_comparison,
        "converged_reference_model_comparison":converged.then_some(raw_comparison),
        "model_maturity_conclusion":serde_json::Value::Null, "full_BRDF_equivalence":"NOT_CLAIMED",
        "two_grid_delta_is_not_a_strict_bound":true, "oracle_convergence_is_not_gpu_error":true,
    })
}
