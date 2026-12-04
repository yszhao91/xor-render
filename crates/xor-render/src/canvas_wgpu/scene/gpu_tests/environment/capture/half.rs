//! 独立binary16解释与旧精度界；拆分不改变已冻结E/F量化数学。

/// IEEE binary16 位解释独立实现，不读 importer 的 half 转换或 shader 工具函数。
fn half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = (bits >> 10) & 31;
    let fraction = bits & 1023;
    match exponent {
        0 => sign * f64::from(fraction) * 2.0_f64.powi(-24),
        31 if fraction == 0 => sign * f64::INFINITY,
        31 => f64::NAN,
        _ => sign * (1.0 + f64::from(fraction) / 1024.0) * 2.0_f64.powi(i32::from(exponent) - 15),
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn decode(bytes: &[u8]) -> Vec<[f64; 4]> {
    assert!(bytes.len().is_multiple_of(8));
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|pixel| {
            std::array::from_fn(|i| {
                let value = half(u16::from_le_bytes([pixel[i * 2], pixel[i * 2 + 1]]));
                assert!(
                    value.is_finite() && value >= 0.0,
                    "非有限或负数生产 HDR 输出：{value}"
                );
                value
            })
        })
        .collect()
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn half_ulp(value: f64) -> f64 {
    if value < 2.0_f64.powi(-14) {
        2.0_f64.powi(-24)
    } else {
        2.0_f64.powi(value.log2().floor() as i32 - 10)
    }
}
