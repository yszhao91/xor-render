//! 有界[-1,1]方向矩的IEEE binary16最近偶数量化，不引入新增依赖。
use xor_base::{XorError, XorResult};
pub(super) fn encode(value: f64) -> XorResult<u16> {
    if !value.is_finite() || value.abs() > 1.0 + 1e-12 {
        return Err(XorError::message("法线矩量化输入超出有限[-1,1]域"));
    }
    let sign = u16::from(value.is_sign_negative()) << 15;
    // f64加权误差只在可证明的末位范围内收回单位域，非作者scale夹值。
    let absolute = value.abs().min(1.0);
    if absolute < 1.0 / 16384.0 {
        return Ok(sign | (absolute * 16777216.0).round_ties_even() as u16);
    }
    let exponent = ((absolute.to_bits() >> 52) & 2047) as i32 - 1023;
    let mantissa = ((absolute * 2.0f64.powi(-exponent) - 1.0) * 1024.0).round_ties_even() as u16;
    Ok(sign | ((((exponent + 15) as u16) << 10) + mantissa))
}
pub(super) fn decode(bits: u16) -> XorResult<f64> {
    let exponent = (bits >> 10) & 31;
    let mantissa = f64::from(bits & 1023);
    if exponent == 31 {
        return Err(XorError::message("法线矩半浮载荷非有限"));
    }
    let absolute = if exponent == 0 {
        mantissa / 16777216.0
    } else {
        (1.0 + mantissa / 1024.0) * 2.0f64.powi(i32::from(exponent) - 15)
    };
    Ok(if bits & 0x8000 != 0 {
        -absolute
    } else {
        absolute
    })
}
