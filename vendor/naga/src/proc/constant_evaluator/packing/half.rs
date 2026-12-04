//! binary16转换复用Naga既有half依赖；常量/override超范围报错，动态值不在此求值。
use super::*;
/// 规范要求先检查输入有限范围，不能仅检查舍入后的half是否Inf（65505仍必须拒绝）。
fn finite_half(value: f32) -> Result<f16, ConstantEvaluatorError> {
    if !value.is_finite() || value.abs() > 65504.0 {
        return Err(ConstantEvaluatorError::Overflow(
            "outside finite binary16 range".into(),
        ));
    }
    Ok(f16::from_f32(value))
}
pub(super) fn evaluate(
    fun: crate::MathFunction,
    input: LiteralVector,
) -> Result<LiteralVector, ConstantEvaluatorError> {
    use crate::MathFunction as M;
    match (fun, input) {
        (M::QuantizeToF16, LiteralVector::F32(values)) => {
            let mut out = ArrayVec::new();
            for value in values {
                out.push(f32::from(finite_half(value)?));
            }
            Ok(LiteralVector::F32(out))
        }
        (M::Pack2x16float, LiteralVector::F32(values)) if values.len() == 2 => {
            let lo = u32::from(finite_half(values[0])?.to_bits());
            let hi = u32::from(finite_half(values[1])?.to_bits());
            Ok(word(lo | (hi << 16)))
        }
        (M::Unpack2x16float, input) => {
            let value = single_word(input)?;
            let lo = f32::from(f16::from_bits(value as u16));
            let hi = f32::from(f16::from_bits((value >> 16) as u16));
            // Inf/NaN常量的拒绝仍归原register_evaluated_expr，保统一因果链。
            let mut values = ArrayVec::new();
            values.push(lo);
            values.push(hi);
            Ok(LiteralVector::F32(values))
        }
        _ => Err(ConstantEvaluatorError::InvalidMathArg),
    }
}
