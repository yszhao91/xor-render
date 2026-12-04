//! ldexp的指数资格与f32缩放只归原Evaluator；前端/特化仅投影原表达式阶段。
use super::*;
fn check_exponent(value: i32, width: crate::Bytes) -> Result<(), ConstantEvaluatorError> {
    let maximum = match width {
        2 => 16,
        4 => 128,
        8 => 1024,
        _ => return Err(ConstantEvaluatorError::InvalidMathArg),
    };
    if value > maximum {
        Err(ConstantEvaluatorError::LdexpExponentTooLarge { value, maximum })
    } else {
        Ok(())
    }
}
impl ConstantEvaluator<'_> {
    /// 独立于base是否运行期，只检查真正Const的指数；原Override由特化时调用。
    pub fn validate_ldexp_exponent(
        &mut self,
        exponent: Handle<Expression>,
        width: crate::Bytes,
    ) -> Result<(), ConstantEvaluatorError> {
        if !self.expression_kind_tracker.is_const(exponent) {
            return Ok(());
        }
        let exponent = self.check_and_get(exponent)?;
        let LiteralVector::I32(values) = self.extract_vec(exponent, true)? else {
            return Err(ConstantEvaluatorError::InvalidMathArg);
        };
        for value in values {
            check_exponent(value, width)?;
        }
        Ok(())
    }
    pub(super) fn ldexp(
        &mut self,
        arg: Handle<Expression>,
        exponent: Handle<Expression>,
        span: Span,
    ) -> Result<Handle<Expression>, ConstantEvaluatorError> {
        let base = self.extract_vec(arg, true)?;
        let exponent = self.extract_vec(exponent, true)?;
        let LiteralVector::I32(exponents) = exponent else {
            return Err(ConstantEvaluatorError::InvalidMathArg);
        };
        if base.len() != exponents.len() {
            return Err(ConstantEvaluatorError::InvalidMathArg);
        }
        let result = match base {
            LiteralVector::F16(values) => {
                let mut output = ArrayVec::new();
                for (value, exponent) in values.into_iter().zip(exponents) {
                    check_exponent(exponent, 2)?;
                    // f32 精确容纳 f16 有效数与所有可表示 f16 结果的精确缩放，
                    // 包括次正规数和舍入中点。仅在这里向目标宽度舍入。
                    output.push(f16::from_f32(libm::scalbnf(f32::from(value), exponent)));
                }
                LiteralVector::F16(output)
            }
            LiteralVector::F32(values) => {
                let mut output = ArrayVec::new();
                for (value, exponent) in values.into_iter().zip(exponents) {
                    check_exponent(exponent, 4)?;
                    // 128和i32::MIN均交已有libm单一缩放primitive。
                    output.push(libm::scalbnf(value, exponent));
                }
                LiteralVector::F32(output)
            }
            _ => {
                return Err(ConstantEvaluatorError::NotImplemented(
                    "ldexp constant evaluation requires f16 or f32".into(),
                ))
            }
        };
        result.register_as_evaluated_expr(self, span)
    }
}
