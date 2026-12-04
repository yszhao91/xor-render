//! 固定上游103a70e5的几何常量算法；复用同一点积，不新增Python数值解释器。
use super::*;
pub(super) fn float_dot<F>(a: &[F], b: &[F]) -> Option<F>
where
    F: num_traits::Float,
{
    let result = a
        .iter()
        .zip(b.iter())
        .map(|(&aa, &bb)| aa * bb)
        .fold(F::zero(), |acc, x| acc + x);
    result.is_finite().then_some(result)
}

fn float_face_forward<F>(
    e1: &[F],
    e2: &[F],
    e3: &[F],
) -> Option<ArrayVec<F, { crate::VectorSize::MAX }>>
where
    F: num_traits::Float,
{
    let d = float_dot(e2, e3)?;

    let mut out = ArrayVec::new();
    for &e in e1 {
        out.push(if d < F::zero() { e } else { -e });
    }
    Some(out)
}

/// 镜面反射沿官方点积组合求值。
fn float_reflect<F>(e1: &[F], e2: &[F]) -> Option<ArrayVec<F, { crate::VectorSize::MAX }>>
where
    F: num_traits::Float,
{
    let d = float_dot(e2, e1)?;
    let two = F::one() + F::one();

    let mut out = ArrayVec::new();
    for (&a, &b) in e1.iter().zip(e2) {
        let r = a - two * d * b;
        if !r.is_finite() {
            return None;
        }
        out.push(r);
    }
    Some(out)
}

/// 折射沿官方公式求值；全反射返回零向量。
fn float_refract<F>(e1: &[F], e2: &[F], e3: F) -> Option<ArrayVec<F, { crate::VectorSize::MAX }>>
where
    F: num_traits::Float,
{
    let d = float_dot(e2, e1)?;
    let one = F::one();

    let k = one - e3 * e3 * (one - d * d);
    if !k.is_finite() {
        return None;
    }

    let mut out = ArrayVec::new();

    // If there is total internal reflection, returns zero vector.
    if k < F::zero() {
        for _ in e1 {
            out.push(F::zero());
        }
        return Some(out);
    }

    let scale = e3 * d + k.sqrt();
    for (&a, &b) in e1.iter().zip(e2) {
        let r = e3 * a - scale * b;
        if !r.is_finite() {
            return None;
        }
        out.push(r);
    }
    Some(out)
}

impl ConstantEvaluator<'_> {
    pub(super) fn geometric(
        &mut self,
        fun: crate::MathFunction,
        arg: Handle<Expression>,
        arg1: Option<Handle<Expression>>,
        arg2: Option<Handle<Expression>>,
        span: Span,
    ) -> Result<Handle<Expression>, ConstantEvaluatorError> {
        match fun {
            crate::MathFunction::FaceForward => {
                // https://www.w3.org/TR/WGSL/#faceForward-builtin
                let e1 = self.extract_vec(arg, false)?;
                let e2 = self.extract_vec(arg1.unwrap(), false)?;
                let e3 = self.extract_vec(arg2.unwrap(), false)?;
                if e1.len() != e2.len() || e1.len() != e3.len() {
                    return Err(ConstantEvaluatorError::InvalidMathArg);
                }

                let result = match_literal_vector!(match (e1, e2, e3) => LiteralVector {
                    Float => |e1, e2, e3| {
                        float_face_forward(e1, e2, e3).ok_or_else(|| {
                            ConstantEvaluatorError::Overflow("in mathfunction::faceforward".into())
                        })?
                    },
                })?;
                result.register_as_evaluated_expr(self, span)
            }
            crate::MathFunction::Reflect => {
                // https://www.w3.org/TR/WGSL/#reflect-builtin
                let e1 = self.extract_vec(arg, false)?;
                let e2 = self.extract_vec(arg1.unwrap(), false)?;
                if e1.len() != e2.len() {
                    return Err(ConstantEvaluatorError::InvalidMathArg);
                }

                let result = match_literal_vector!(match (e1, e2) => LiteralVector {
                    Float => |e1, e2| {
                        float_reflect(e1, e2)
                            .ok_or_else(|| ConstantEvaluatorError::Overflow("in mathfunction::reflect".into()))?
                    },
                })?;
                result.register_as_evaluated_expr(self, span)
            }
            crate::MathFunction::Refract => {
                // https://www.w3.org/TR/WGSL/#refract-builtin
                let e1 = self.extract_vec(arg, false)?;
                let e2 = self.extract_vec(arg1.unwrap(), false)?;
                // `e3` is the scalar ratio of indices of refraction, extracted
                // as a LiteralVector like `e1` and `e2`.
                let e3 = self.extract_vec(arg2.unwrap(), true)?;
                if e1.len() != e2.len() || e3.len() != 1 {
                    return Err(ConstantEvaluatorError::InvalidMathArg);
                }

                let result = match_literal_vector!(match (e1, e2, e3) => LiteralVector {
                    Float => |e1, e2, e3| {
                        float_refract(e1, e2, e3[0])
                            .ok_or_else(|| ConstantEvaluatorError::Overflow("in mathfunction::refract".into()))?
                    },
                })?;
                result.register_as_evaluated_expr(self, span)
            }

            _ => Err(ConstantEvaluatorError::InvalidMathArg),
        }
    }
}
