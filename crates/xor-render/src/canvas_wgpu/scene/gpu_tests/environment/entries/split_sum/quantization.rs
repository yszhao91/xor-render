//! 保留旧RNE假设及其.5ULP失败诊断；当前原生格式验收位于native_format。
use super::*;

fn value(bits: u16) -> f64 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = (bits >> 10) & 31;
    let mantissa = bits & 1023;
    if exponent == 0 {
        sign * f64::from(mantissa) * 2.0_f64.powi(-24)
    } else {
        sign * (1.0 + f64::from(mantissa) / 1024.0) * 2.0_f64.powi(i32::from(exponent) - 15)
    }
}

/// 正有限f32的下邻，来自位布局/子正规绝对间距；不调用生产half转换。
fn lower_bits(raw: f32) -> u16 {
    if raw == 0.0 {
        return ((raw.to_bits() >> 16) & 0x8000) as u16;
    }
    if raw < 2.0_f32.powi(-14) {
        return (f64::from(raw) * 2.0_f64.powi(24)).floor() as u16;
    }
    let bits = raw.to_bits();
    let exponent = ((bits >> 23) & 255) as i32 - 127;
    ((exponent + 15) as u16) << 10 | ((bits & 0x7f_ffff) >> 13) as u16
}

fn candidates(raw: f32) -> (u16, u16, u16) {
    let lower = lower_bits(raw);
    let exact = f64::from(raw) == value(lower);
    let upper = if exact { lower } else { lower + 1 };
    let down = f64::from(raw) - value(lower);
    let up = value(upper) - f64::from(raw);
    let nearest = if down < up || (down == up && lower & 1 == 0) {
        lower
    } else {
        upper
    };
    (lower, upper, nearest)
}

pub(super) fn report(raw: f64, observed_half: f64) -> serde_json::Value {
    if !raw.is_finite()
        || !observed_half.is_finite()
        || !(0.0..=65504.0).contains(&raw)
        || !(0.0..=65504.0).contains(&observed_half)
    {
        return serde_json::json!({"status":"OUTSIDE_POSITIVE_FINITE_BINARY16_DOMAIN",
            "actual32F":raw,"observed16F":observed_half});
    }
    let (lower, upper, nearest) = candidates(raw as f32);
    // observed_half已由真实readback bytes精确解码；有限half一一恢复原位，负零保留符号。
    let actual_bits = lower_bits(observed_half as f32);
    let original_bound = 0.5 * capture::half_ulp(observed_half);
    serde_json::json!({
        "actual32F":raw,"actual32F_bits":format!("0x{:08x}",(raw as f32).to_bits()),
        "observed16F":observed_half,"observed16F_bits":format!("0x{actual_bits:04x}"),
        "lower16F":value(lower),"lower16F_bits":format!("0x{lower:04x}"),
        "upper16F":value(upper),"upper16F_bits":format!("0x{upper:04x}"),
        "candidate_RNE16F":value(nearest),"candidate_RNE_bits":format!("0x{nearest:04x}"),
        "candidate_RTZ16F":value(lower),"candidate_RTZ_bits":format!("0x{lower:04x}"),
        "matches_RNE":actual_bits==nearest,"matches_RTZ":actual_bits==lower,
        "signed_conversion_error":observed_half-raw,"abs_conversion_error":(observed_half-raw).abs(),
        "original_half_ULP_bound":original_bound,
        "within_original_half_ULP":(observed_half-raw).abs()<=original_bound,
        "candidate_is_not_native_rounding_proof":true,
        "observed_bits_recovered_from_exact_finite_half_readback":true,
    })
}

#[test]
fn binary16_neighbors_and_even_ties_are_independent_bit_contracts() {
    for (raw, expected) in [
        (0.0_f32, (0x0000, 0x0000, 0x0000)),
        (-0.0_f32, (0x8000, 0x8000, 0x8000)),
        (1.0, (0x3c00, 0x3c00, 0x3c00)),
        (1.0 + 0.5 / 1024.0, (0x3c00, 0x3c01, 0x3c00)),
        (1.0 + 39.5 / 1024.0, (0x3c27, 0x3c28, 0x3c28)),
        (f32::from_bits(0x3f84_fd8f), (0x3c27, 0x3c28, 0x3c28)),
        (1.0 - 0.5 / 2048.0, (0x3bff, 0x3c00, 0x3c00)),
        (2.0_f32.powi(-25), (0x0000, 0x0001, 0x0000)),
        (0.75 * 2.0_f32.powi(-24), (0x0000, 0x0001, 0x0001)),
        (65504.0, (0x7bff, 0x7bff, 0x7bff)),
    ] {
        assert_eq!(candidates(raw), expected, "32F={raw}");
    }
    let observation = report(f64::from(f32::from_bits(0x3f84_fd8f)), value(0x3c27));
    assert_eq!(observation["matches_RNE"], false);
    assert_eq!(observation["matches_RTZ"], true);
    assert_eq!(observation["within_original_half_ULP"], false);
}
