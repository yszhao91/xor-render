//! 作者维度/尺度精确预期与原始采样差异；analytic LOD明确不等于硬件查询。
use super::*;
use serde_json::{json, Value};

pub(super) const WIDTH: u32 = 5;
pub(super) const HEIGHT: u32 = 62;
pub(super) const HEADER_WORDS: usize = 40;
// 每项为UV、dx、dy；公开独立矩阵包含重复边界和横纵/斜向足迹。
const INPUTS: [[f32; 6]; 6] = [
    [0.0137, 0.281, 0.00390625, 0.0, 0.0, 0.00390625],
    [0.375, 0.4375, 0.0078125, 0.0, 0.0, 0.0078125],
    [0.731, 0.213, 0.015625, 0.0, 0.0, 0.015625],
    [1.371, -0.237, 0.03125, 0.0, 0.0, 0.03125],
    [0.1873, 0.6231, 0.014, 0.003, 0.002, 0.011],
    [0.6667, 0.3333, 0.011, 0.001, -0.002, 0.005],
];

pub(super) fn wgsl_inputs() -> String {
    let entries = INPUTS.map(|v| {
        format!(
            "E52ProbeInput(vec2<f32>({:?},{:?}),vec2<f32>({:?},{:?}),vec2<f32>({:?},{:?}))",
            v[0], v[1], v[2], v[3], v[4], v[5],
        )
    });
    format!(
        "const E52_INPUTS = array<E52ProbeInput,6>({});",
        entries.join(",")
    )
}

pub(super) fn expected_header(assets: &RenderAssetSnapshot, firsts: [u32; 5]) -> Vec<u32> {
    let mut words = Vec::with_capacity(HEADER_WORDS);
    for (slot, first) in firsts.iter().copied().enumerate() {
        let asset = &assets.textures[slot];
        let mip = &asset.mips[first as usize];
        words.extend([
            mip.width,
            mip.height,
            asset.mips.len() as u32 - first,
            slot as u32,
        ]);
    }
    for (asset, first) in assets.textures.iter().zip(firsts) {
        let s = &asset.mips[0];
        let r = &asset.mips[first as usize];
        let power = 2.0_f64.powi(first as i32);
        words.extend([
            ((f64::from(s.width) / (power * f64::from(r.width))) as f32).to_bits(),
            ((f64::from(s.height) / (power * f64::from(r.height))) as f32).to_bits(),
        ]);
    }
    // sampling48最后zw为零，头第二行最后两像素也为零。
    words.resize(HEADER_WORDS, 0);
    words
}

fn pixel(words: &[u32], slot: usize, row: usize) -> [u32; 4] {
    let start = (row * WIDTH as usize + slot) * 4;
    words[start..start + 4].try_into().unwrap()
}
fn comparison(a: [u32; 4], r: [u32; 4]) -> Value {
    let actual = a.map(f32::from_bits);
    let reference = r.map(f32::from_bits);
    let differences = a.into_iter().zip(r).filter(|(x, y)| x != y).count();
    let maximum = actual
        .into_iter()
        .zip(reference)
        .map(|(x, y)| (f64::from(x) - f64::from(y)).abs())
        .fold(0.0, f64::max);
    json!({"actual_bits":a,"reference_bits":r,"actual_f32":actual,
        "reference_f32":reference,"different_components":differences,"max_abs":maximum})
}
fn analytic_lod(words: &[u32], slot: usize, row: usize) -> f64 {
    let dimensions = pixel(words, slot, 0);
    let derivatives = pixel(words, slot, row + 2).map(f32::from_bits);
    let width = f64::from(dimensions[0]);
    let height = f64::from(dimensions[1]);
    let dx = (f64::from(derivatives[0]) * width).hypot(f64::from(derivatives[1]) * height);
    let dy = (f64::from(derivatives[2]) * width).hypot(f64::from(derivatives[3]) * height);
    dx.max(dy).log2()
}

pub(super) fn report(
    a: &[u32],
    r: &[u32],
    aa: &[u32],
    rr: &[u32],
    expected: &[u32],
    identities: Value,
) -> Value {
    let mut samples = Vec::new();
    let mut fixed_differences = 0;
    let mut scaled_differences = 0;
    let mut raw_differences = 0;
    for (input, public) in INPUTS.iter().enumerate() {
        let row = 2 + input * 10;
        for slot in 0..5 {
            let fixed = [0.0, 0.5, 1.0, 2.0]
                .into_iter()
                .enumerate()
                .map(|(i, level)| {
                    let left = pixel(a, slot, row + 3 + i);
                    let right = pixel(r, slot, row + 3 + i);
                    fixed_differences +=
                        left.into_iter().zip(right).filter(|(x, y)| x != y).count();
                    json!({"level":level,"comparison":comparison(left,right)})
                })
                .collect::<Vec<_>>();
            let scaled_a = pixel(a, slot, row + 7);
            let scaled_r = pixel(r, slot, row + 7);
            let raw_a = pixel(a, slot, row + 8);
            let raw_r = pixel(r, slot, row + 8);
            scaled_differences += scaled_a
                .into_iter()
                .zip(scaled_r)
                .filter(|(x, y)| x != y)
                .count();
            raw_differences += raw_a.into_iter().zip(raw_r).filter(|(x, y)| x != y).count();
            samples.push(json!({
                "input":input,"slot":slot,"public_uv_dx_dy":public,
                "actual_public_input_bits":[pixel(a,slot,row),pixel(a,slot,row+1)],
                "reference_public_input_bits":[pixel(r,slot,row),pixel(r,slot,row+1)],
                "actual_scaled_derivative_bits":pixel(a,slot,row+2),
                "reference_scaled_derivative_bits":pixel(r,slot,row+2),
                "fixed_levels":fixed,
                "grad_scaled":comparison(scaled_a,scaled_r),
                "grad_unscaled":comparison(raw_a,raw_r),
                "gpu_alpha_scaled_raw_and_cutoff_ge_bits":{
                    "actual":pixel(a,slot,row+9),"reference":pixel(r,slot,row+9)},
                "analytic_isotropic_lod_not_hardware_query":{
                    "actual":analytic_lod(a,slot,row),"reference":analytic_lod(r,slot,row)},
            }));
        }
    }
    json!({
        "schema":"XOR_E52_SAMPLING_DOMAIN_OBSERVATION_V1",
        "extent":[WIDTH,HEIGHT],"header_rows":2,"rows_per_input":10,
        "row_modes":["uv_dx_bits","dy_scale_bits","scaled_dx_dy_bits",
            "fixed0","fixed0.5","fixed1","fixed2","grad_scaled","grad_unscaled",
            "alpha_scaled_bits_alpha_raw_bits_scaled_ge055_raw_ge055"],
        "expected_header_words":expected,
        "actual_header_words":&a[..HEADER_WORDS],"reference_header_words":&r[..HEADER_WORDS],
        "actual_after_header_words":&aa[..HEADER_WORDS],"reference_after_header_words":&rr[..HEADER_WORDS],
        "actual_before_after_all_words_same":a==aa,
        "reference_before_after_all_words_same":r==rr,
        "identities":identities,"samples":samples,
        "observation_only_no_tolerance_pass":true,
        "different_components":{"fixed_level":fixed_differences,
            "grad_scaled":scaled_differences,"grad_unscaled":raw_differences},
        "scope":"given public gradients; not production mesh interpolants or hardware queryLOD",
    })
}
