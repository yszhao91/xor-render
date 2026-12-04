//! normalized常量求值复用proc唯一通道规格；高精度合法路径不强制GPU邻值都相等。
use super::*;
pub(super) fn evaluate(
    fun: crate::MathFunction,
    input: LiteralVector,
) -> Result<LiteralVector, ConstantEvaluatorError> {
    use crate::MathFunction as M;
    let spec = crate::proc::NormalizedPack::from_math(fun)
        .ok_or(ConstantEvaluatorError::InvalidMathArg)?;
    let packing = matches!(
        fun,
        M::Pack4x8snorm | M::Pack4x8unorm | M::Pack2x16snorm | M::Pack2x16unorm
    );
    if packing {
        let LiteralVector::F32(values) = input else {
            return Err(ConstantEvaluatorError::InvalidMathArg);
        };
        if values.len() != spec.lanes() as usize {
            return Err(ConstantEvaluatorError::InvalidMathArg);
        }
        let mut result = 0;
        for (i, value) in values.into_iter().enumerate() {
            if !value.is_finite() {
                return Err(ConstantEvaluatorError::InvalidMathArg);
            }
            // 固定WGSL15.7.4允许更准确实现；动态邻值oracle另保逐阶段允许集合。
            let value = f64::from(value).clamp(f64::from(spec.lower()), 1.0);
            let integer = (0.5 + f64::from(spec.scale()) * value).floor() as i32;
            result |= ((integer as u32) & spec.mask()) << (spec.bits * i as u32);
        }
        Ok(word(result))
    } else {
        let value = single_word(input)?;
        let mut out = ArrayVec::new();
        for i in 0..spec.lanes() {
            let chunk = (value >> (spec.bits * i)) & spec.mask();
            let integer = if spec.signed {
                ((chunk << (32 - spec.bits)) as i32) >> (32 - spec.bits)
            } else {
                chunk as i32
            };
            out.push((f64::from(integer) / f64::from(spec.scale())).max(-1.0) as f32);
        }
        Ok(LiteralVector::F32(out))
    }
}
