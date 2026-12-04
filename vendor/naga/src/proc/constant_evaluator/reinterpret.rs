//! 原位重解释与 binary16 重组只操作位。常量 Literal 沿原注册和资格验证。
use super::*;
impl ConstantEvaluator<'_> {
    pub(super) fn reinterpret_32(
        &mut self,
        expr: Handle<Expression>,
        kind: ScalarKind,
        span: Span,
    ) -> Result<Handle<Expression>, ConstantEvaluatorError> {
        let input = self.extract_vec(expr, true)?;
        let mut words = ArrayVec::<u32, { crate::VectorSize::MAX }>::new();
        match input {
            LiteralVector::F32(values) => {
                for value in values {
                    words.push(value.to_bits());
                }
            }
            LiteralVector::I32(values) => {
                for value in values {
                    words.push(value as u32);
                }
            }
            LiteralVector::U32(values) => words = values,
            _ => {
                return Err(ConstantEvaluatorError::NotImplemented(
                    "bitcast requires same-shape 32-bit values in constant evaluation".into(),
                ))
            }
        }
        let result = match kind {
            ScalarKind::Float => {
                let mut values = ArrayVec::new();
                for word in words {
                    values.push(f32::from_bits(word));
                }
                LiteralVector::F32(values)
            }
            ScalarKind::Sint => {
                let mut values = ArrayVec::new();
                for word in words {
                    values.push(word as i32);
                }
                LiteralVector::I32(values)
            }
            ScalarKind::Uint => LiteralVector::U32(words),
            _ => return Err(ConstantEvaluatorError::InvalidMathArg),
        };
        result.register_as_evaluated_expr(self, span)
    }
}

impl ConstantEvaluator<'_> {
    pub(super) fn reinterpret_f16(
        &mut self,
        expr: Handle<Expression>,
        fun: crate::MathFunction,
        span: Span,
    ) -> Result<Handle<Expression>, ConstantEvaluatorError> {
        let input = self.extract_vec(expr, true)?;
        let result = match (fun, input) {
            (crate::MathFunction::BitcastToF16, LiteralVector::U32(words))
                if (1..=2).contains(&words.len()) =>
            {
                let mut halves = ArrayVec::new();
                for word in words {
                    halves.push(f16::from_bits(word as u16));
                    halves.push(f16::from_bits((word >> 16) as u16));
                }
                LiteralVector::F16(halves)
            }
            (crate::MathFunction::BitcastFromF16, LiteralVector::F16(halves))
                if matches!(halves.len(), 2 | 4) =>
            {
                let mut words = ArrayVec::new();
                for pair in halves.chunks_exact(2) {
                    words.push(u32::from(pair[0].to_bits()) | (u32::from(pair[1].to_bits()) << 16));
                }
                LiteralVector::U32(words)
            }
            _ => return Err(ConstantEvaluatorError::InvalidMathArg),
        };
        result.register_as_evaluated_expr(self, span)
    }
}
