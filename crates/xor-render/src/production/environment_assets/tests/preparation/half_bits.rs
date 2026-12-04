//! 完整half邻域由整数位码和精确中点给出期望，不用生产forward实现当oracle。
use super::*;
use half::f16;

#[test]
fn all_31744_nonnegative_finite_half_codes_and_negative_zero_are_exact() {
    let mut expected: Vec<u16> = (0..=0x7bff).collect();
    expected.push(0x8000);
    let values: Vec<_> = expected
        .iter()
        .map(|code| f16::from_bits(*code).to_f32_const())
        .collect();
    let input = support::components(&values);
    let assets = support::all_variants(&input);
    for asset in assets {
        support::rgb_codes(asset.rgba16f_le(), &expected);
        assert_eq!(asset.quantization().nonzero_rgb_samples, 31743);
        assert_eq!(asset.quantization().underflow_rgb_samples, 0);
        assert_eq!(asset.quantization().max_absolute_error.to_bits(), 0);
        assert_eq!(asset.quantization().rms_absolute_error.to_bits(), 0);
    }
}

#[test]
fn all_31743_half_intervals_obey_even_midpoint_and_adjacent_f32_codes() {
    let mut values = Vec::with_capacity(31743 * 3);
    let mut expected = Vec::with_capacity(31743 * 3);
    for lower in 0_u16..0x7bff {
        let a = f64::from(f16::from_bits(lower).to_f32_const());
        let b = f64::from(f16::from_bits(lower + 1).to_f32_const());
        let exact_midpoint = (a + b) * 0.5;
        let midpoint = exact_midpoint as f32;
        assert_eq!(
            f64::from(midpoint),
            exact_midpoint,
            "half中点可由f32精确表示"
        );
        let bits = midpoint.to_bits();
        values.extend([f32::from_bits(bits - 1), midpoint, f32::from_bits(bits + 1)]);
        expected.extend([
            lower,
            if lower & 1 == 0 { lower } else { lower + 1 },
            lower + 1,
        ]);
    }
    assert_eq!(values.len(), 31743 * 3);
    let input = support::components(&values);
    for asset in support::all_variants(&input) {
        support::rgb_codes(asset.rgba16f_le(), &expected);
        assert!(asset.quantization().max_absolute_error > 0.0);
    }
}

#[test]
fn tiny_normal_transition_and_largest_legal_float_keep_explicit_bits() {
    let tiny = 2.0_f32.powi(-25);
    let transition = 1023.5_f32 * 2.0_f32.powi(-24);
    let values = [
        0.0,
        -0.0,
        f32::from_bits(1),
        f32::from_bits(0x007f_ffff),
        f32::from_bits(0x0080_0000),
        f32::from_bits(tiny.to_bits() - 1),
        tiny,
        f32::from_bits(tiny.to_bits() + 1),
        2.0_f32.powi(-24),
        f32::from_bits(transition.to_bits() - 1),
        transition,
        f32::from_bits(transition.to_bits() + 1),
        2.0_f32.powi(-14),
        f32::from_bits(65504.0_f32.to_bits() - 1),
        65504.0,
    ];
    let expected = [
        0, 0x8000, 0, 0, 0, 0, 0, 1, 1, 0x03ff, 0x0400, 0x0400, 0x0400, 0x7bff, 0x7bff,
    ];
    for asset in support::all_variants(&support::components(&values)) {
        support::rgb_codes(asset.rgba16f_le(), &expected);
        assert_eq!(asset.quantization().underflow_rgb_samples, 5);
    }
}
