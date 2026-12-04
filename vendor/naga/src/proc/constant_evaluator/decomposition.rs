//! 匿名分解结果沿原预声明类型和常量注册。f16 的分量经精确 f32 中间值计算。
use super::*;
use crate::{MathFunction, PredeclaredType, VectorSize};

impl ConstantEvaluator<'_> {
    pub(super) fn decompose(
        &mut self,
        fun: MathFunction,
        arg: Handle<Expression>,
        span: Span,
    ) -> Result<Handle<Expression>, ConstantEvaluatorError> {
        let values = self.extract_vec(arg, true)?;
        let scalar = match values {
            LiteralVector::F16(_) => crate::Scalar::F16,
            LiteralVector::F32(_) => crate::Scalar::F32,
            _ => {
                return Err(ConstantEvaluatorError::NotImplemented(format!(
                    "{fun:?} constant evaluation requires f16 or f32"
                )))
            }
        };
        let size = match values.len() {
            1 => None,
            2 => Some(VectorSize::Bi),
            3 => Some(VectorSize::Tri),
            4 => Some(VectorSize::Quad),
            _ => return Err(ConstantEvaluatorError::InvalidMathArg),
        };
        let result = match fun {
            MathFunction::Modf => PredeclaredType::ModfResult { size, scalar },
            MathFunction::Frexp => PredeclaredType::FrexpResult { size, scalar },
            _ => return Err(ConstantEvaluatorError::InvalidMathArg),
        };
        let ty = *self
            .special_types
            .predeclared_types
            .get(&result)
            .ok_or(ConstantEvaluatorError::InvalidMathArg)?;

        let narrow = |value| {
            if scalar == crate::Scalar::F16 {
                Literal::F16(f16::from_f32(value))
            } else {
                Literal::F32(value)
            }
        };
        let mut fraction = ArrayVec::new();
        let mut second = ArrayVec::new();
        for value in values.to_literal_vec() {
            let f32_value = match value {
                Literal::F16(value) => f32::from(value),
                Literal::F32(value) => value,
                _ => return Err(ConstantEvaluatorError::InvalidMathArg),
            };
            // 两种 libm 原语保留符号零。f16 的有效位及其分解分量均能精确表示。
            if fun == MathFunction::Modf {
                let (part, whole) = libm::modff(f32_value);
                fraction.push(narrow(part));
                second.push(narrow(whole));
            } else {
                let (part, exponent) = libm::frexpf(f32_value);
                fraction.push(narrow(part));
                second.push(Literal::I32(exponent));
            }
        }
        let fraction =
            LiteralVector::from_literal_vec(fraction)?.register_as_evaluated_expr(self, span)?;
        let second =
            LiteralVector::from_literal_vec(second)?.register_as_evaluated_expr(self, span)?;
        self.register_evaluated_expr(
            Expression::Compose {
                ty,
                components: vec![fraction, second],
            },
            span,
        )
    }
}
