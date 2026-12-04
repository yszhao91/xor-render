//! 三种predeclared结果共用字段目录；匿名类型从真实builtin或值复制推导。
use super::super::math::float_shape;
use super::super::*;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::python::lowering) enum BuiltinResult {
    Modf(Scalar, usize),
    Frexp(Scalar, usize),
    AtomicCompare(Scalar),
}
impl BuiltinResult {
    pub(in crate::python::lowering) fn field(&self, name: &str) -> Option<Ty> {
        let shape = |scalar, count| {
            if count == 1 {
                Ty::Scalar(scalar)
            } else {
                Ty::Vector(scalar, count)
            }
        };
        Some(match (self, name) {
            (Self::Modf(s, n), "fract" | "whole") | (Self::Frexp(s, n), "fract") => shape(*s, *n),
            (Self::Frexp(_, n), "exp") => shape(Scalar::I32, *n),
            (Self::AtomicCompare(s), "old_value") => Ty::Scalar(*s),
            (Self::AtomicCompare(_), "exchanged") => Ty::Scalar(Scalar::Bool),
            _ => return None,
        })
    }
}
impl Ty {
    /// WGSL不能在变量/签名中明示这些类型名；数组沿元素资格递归，不拼synthetic名字。
    pub(in crate::python::lowering) fn unnameable(&self) -> bool {
        match self {
            Self::BuiltinResult(_) => true,
            Self::Array(element, _) => element.unnameable(),
            _ => false,
        }
    }
}
impl Compiler<'_> {
    pub(in crate::python::lowering) fn predeclared_math(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        values: &[Value],
    ) -> Result<Value> {
        let [value] = values else {
            return Err(self.error(call, ctx, "modf/frexp接受一个f16/f32标量或浮点向量"));
        };
        let Some(scalar) = float_shape(&value.ty) else {
            return Err(self.error(
                call,
                ctx,
                "modf/frexp接受f16/f32标量或vec2..4浮点向量，不隐式强转整数",
            ));
        };
        let width = value.ty.width();
        let ty = Ty::BuiltinResult(if name == "modf" {
            BuiltinResult::Modf(scalar, width)
        } else {
            BuiltinResult::Frexp(scalar, width)
        });
        Ok(Value::new(format!("{name}({})", value.code), ty).with_stage(value.stage))
    }
}
