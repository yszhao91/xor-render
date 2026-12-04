//! 整数打包采用明确掩码/符号扩展；wrap与Clamp是不同的WGSL重载。
use super::*;
pub(super) fn evaluate(
    fun: crate::MathFunction,
    input: LiteralVector,
) -> Result<LiteralVector, ConstantEvaluatorError> {
    use crate::MathFunction as M;
    match (fun, input) {
        (M::Pack4xI8 | M::Pack4xI8Clamp, LiteralVector::I32(values)) if values.len() == 4 => {
            let mut result = 0u32;
            for (i, value) in values.into_iter().enumerate() {
                let value = if fun == M::Pack4xI8Clamp {
                    value.clamp(-128, 127)
                } else {
                    value
                };
                result |= ((value as u32) & 255) << (8 * i);
            }
            Ok(word(result))
        }
        (M::Pack4xU8 | M::Pack4xU8Clamp, LiteralVector::U32(values)) if values.len() == 4 => {
            let mut result = 0u32;
            for (i, value) in values.into_iter().enumerate() {
                let value = if fun == M::Pack4xU8Clamp {
                    value.min(255)
                } else {
                    value
                };
                result |= (value & 255) << (8 * i);
            }
            Ok(word(result))
        }
        (M::Unpack4xI8, input) => {
            let value = single_word(input)?;
            let mut out = ArrayVec::new();
            for i in 0..4 {
                out.push(((value >> (8 * i)) as u8 as i8) as i32);
            }
            Ok(LiteralVector::I32(out))
        }
        (M::Unpack4xU8, input) => {
            let value = single_word(input)?;
            let mut out = ArrayVec::new();
            for i in 0..4 {
                out.push((value >> (8 * i)) & 255);
            }
            Ok(LiteralVector::U32(out))
        }
        _ => Err(ConstantEvaluatorError::InvalidMathArg),
    }
}
