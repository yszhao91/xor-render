//! 原Full-clamp的实际误差观测；没有容差阈值，不替代独立作者裁尾GPU参考。
use super::{fixture as f, *};

pub(super) fn observe(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    firsts: [u32; 5],
    actual: &f::Capture,
    label: &str,
) {
    let (mut reference, samplers) =
        super::reference::clamp_reference(context, scene, assets, config, firsts);
    let fullclamp = f::draw(&mut reference, context);
    for (suffix, capture) in [("relocated", actual), ("fullclamp", &fullclamp)] {
        let name = format!("{label}-{suffix}");
        super::super::image::save(&name, "rgba", &capture.output);
        super::super::image::save(&name, "rgba16f", &capture.hdr);
    }
    assert_eq!(actual.output.len(), fullclamp.output.len());
    assert_eq!(actual.hdr.len(), fullclamp.hdr.len());
    let rgba = actual
        .output
        .iter()
        .zip(&fullclamp.output)
        .map(|(a, b)| a.abs_diff(*b))
        .collect::<Vec<_>>();
    let mut count = 0;
    let mut max_abs = 0.0_f64;
    let mut max_relative = 0.0_f64;
    let mut max_half_steps = 0;
    let mut all_changed_subnormal = true;
    for (a, b) in actual
        .hdr
        .as_chunks::<2>()
        .0
        .iter()
        .zip(fullclamp.hdr.as_chunks::<2>().0)
    {
        let (a_bits, b_bits) = (u16::from_le_bytes(*a), u16::from_le_bytes(*b));
        let a = super::super::hdr_probe::half(a_bits);
        let b = super::super::hdr_probe::half(b_bits);
        assert!(
            a.is_finite() && b.is_finite(),
            "误差观测不得静默忽略NaN/Inf"
        );
        if a_bits != b_bits {
            count += 1;
            max_abs = max_abs.max((a - b).abs());
            if a.abs().max(b.abs()) > 0.0 {
                max_relative = max_relative.max((a - b).abs() / a.abs().max(b.abs()));
            }
            // 此fixture为非负HDR；原half编码间距用于观察，不构造通过容差。
            assert_eq!(a_bits & 0x8000, b_bits & 0x8000);
            max_half_steps = max_half_steps.max(a_bits.abs_diff(b_bits));
            all_changed_subnormal &= a_bits & 0x7c00 == 0 && b_bits & 0x7c00 == 0;
        }
    }
    f::json(
        label,
        serde_json::json!({
            "contract":"OBSERVATION_ONLY_NOT_BITEXACT_NOT_ACCEPTANCE_TOLERANCE",
            "actual_rgba_components":rgba.len(),
            "actual_rgba_different_components":rgba.iter().filter(|value| **value != 0).count(),
            "actual_rgba_max_abs":rgba.iter().max().copied().unwrap_or(0),
            "actual_hdr_components":actual.hdr.len()/2,
            "actual_hdr_different_components":count,
            "actual_hdr_max_abs":max_abs,
            "actual_hdr_max_symmetric_relative":max_relative,
            "actual_hdr_max_same_sign_half_encoding_steps":max_half_steps,
            "actual_changed_half_values_all_subnormal":all_changed_subnormal,
            "strict_oracle":"same production Shader/PSO/8 bindings + independently authored tail snapshot via normal Full upload + original authored48B",
            "precision_reference":"original full TextureView + source absolute LOD sampler clamps;13 binding Shader variant",
        }),
    );
    drop((reference, samplers));
}
