//! 与生产f64乘法/half库独立的整数oracle；不参与作者程序执行。
/// normalized舍入只按binary32位模式构成整数有理数，处理半格tie向正无穷。
pub(super) fn norm(value: f32, bits: u32, signed: bool) -> u32 {
    let value = value.clamp(if signed { -1.0 } else { 0.0 }, 1.0);
    let raw = value.to_bits();
    let negative = raw >> 31 != 0;
    let exp = (raw >> 23) & 255;
    let significand = if exp == 0 {
        raw & 0x7fffff
    } else {
        (raw & 0x7fffff) | 0x800000
    };
    let scale = if signed {
        (1u64 << (bits - 1)) - 1
    } else {
        (1u64 << bits) - 1
    };
    let numerator = u64::from(significand) * scale;
    let shift = if exp == 0 { 149 } else { 150 - exp };
    let rounded = if shift >= 64 {
        0
    } else {
        let whole = numerator >> shift;
        let rest = numerator & ((1u64 << shift) - 1);
        let half = 1u64 << (shift - 1);
        whole + u64::from(if negative { rest > half } else { rest >= half })
    };
    let integer = if negative {
        -(rounded as i64)
    } else {
        rounded as i64
    };
    (integer as u32) & ((1u32 << bits) - 1)
}
/// 独立整数RTE转换，只接本组有限binary16范围；不调用生产half或float运算。
pub(super) fn half(value: f32) -> u16 {
    assert!(value.is_finite() && value.abs() <= 65504.0);
    let raw = value.to_bits();
    let sign = ((raw >> 16) & 0x8000) as u16;
    let exponent = (raw >> 23) & 255;
    let mantissa = raw & 0x7fffff;
    if exponent < 102 {
        return sign;
    }
    let (significand, shift, base) = if exponent < 113 {
        (mantissa | 0x800000, 126 - exponent, 0)
    } else {
        (mantissa, 13, (exponent - 112) << 10)
    };
    let quotient = significand >> shift;
    let remainder = significand & ((1u32 << shift) - 1);
    let midpoint = 1u32 << (shift - 1);
    let add = u32::from(remainder > midpoint || remainder == midpoint && quotient & 1 != 0);
    sign | ((base + quotient + add) as u16)
}
pub(super) fn pack(values: &[f32], bits: u32, signed: bool) -> u32 {
    values.iter().enumerate().fold(0, |sum, (i, &x)| {
        sum | (norm(x, bits, signed) << (bits * i as u32))
    })
}
