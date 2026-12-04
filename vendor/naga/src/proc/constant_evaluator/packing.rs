//! WGSL17.9/17.10常量求值只归现有Naga evaluator；每次最多4个分量。
use super::*;
mod half;
mod integer;
mod normalized;
impl ConstantEvaluator<'_> {
    pub(super) fn data_packing(
        &mut self,
        fun: crate::MathFunction,
        arg: Handle<Expression>,
        span: Span,
    ) -> Result<Handle<Expression>, ConstantEvaluatorError> {
        use crate::MathFunction as M;
        let input = self.extract_vec(arg, true)?;
        let result = match fun {
            M::QuantizeToF16 | M::Pack2x16float | M::Unpack2x16float => half::evaluate(fun, input)?,
            M::Pack4xI8
            | M::Pack4xU8
            | M::Pack4xI8Clamp
            | M::Pack4xU8Clamp
            | M::Unpack4xI8
            | M::Unpack4xU8 => integer::evaluate(fun, input)?,
            _ => normalized::evaluate(fun, input)?,
        };
        result.register_as_evaluated_expr(self, span)
    }
}
fn word(value: u32) -> LiteralVector {
    let mut values = ArrayVec::new();
    values.push(value);
    LiteralVector::U32(values)
}
fn single_word(input: LiteralVector) -> Result<u32, ConstantEvaluatorError> {
    match input {
        LiteralVector::U32(values) if values.len() == 1 => Ok(values[0]),
        _ => Err(ConstantEvaluatorError::InvalidMathArg),
    }
}
