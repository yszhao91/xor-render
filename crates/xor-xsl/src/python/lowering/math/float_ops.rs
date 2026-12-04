//! 新增原生浮点数学严格匹配WGSL重载；不改变旧helper参数顺序或数值算法。
use super::*;
impl Compiler<'_> {
    pub(super) fn float_math(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        values: &[Value],
    ) -> Option<Result<Value>> {
        if name == "ldexp" {
            return Some((|| {
                let [value, exponent] = values else {
                    return Err(self.error(call, ctx, "ldexp需要浮点值和同形i32指数两个参数"));
                };
                if float_shape(&value.ty).is_none() {
                    return Err(self.error(call, ctx, "ldexp值须为f16/f32标量或vec2/3/4"));
                }
                let expected = value.ty.with_scalar(Scalar::I32);
                if exponent.ty != expected {
                    return Err(self.error(call, ctx, "ldexp指数须为同形i32；不广播或隐式转换"));
                }
                Ok(native_value(name, values, value.ty.clone()))
            })());
        }
        let arity = match name {
            "cosh" | "sinh" | "tanh" | "acosh" | "asinh" | "atanh" | "quantizeToF16" => 1,
            "fma" | "faceForward" | "refract" => 3,
            "reflect" => 2,
            _ => return None,
        };
        Some((|| {
            if values.len() != arity {
                return Err(self.error(call, ctx, format!("{name}需要{arity}个位置实参")));
            }
            let ty = &values[0].ty;
            let Some(scalar) = float_shape(ty) else {
                return Err(self.error(
                    call,
                    ctx,
                    format!("{name}需要f16/f32标量或vec2/3/4浮点向量"),
                ));
            };
            if name == "quantizeToF16" && scalar != Scalar::F32 {
                return Err(self.error(call, ctx, "quantizeToF16只接受f32标量或向量"));
            }
            if matches!(name, "faceForward" | "reflect" | "refract")
                && !matches!(ty, Ty::Vector(_, 2..=4))
            {
                return Err(self.error(call, ctx, "几何内建需要vec2/3/4浮点向量"));
            }
            let eta = Ty::Scalar(scalar);
            for (index, value) in values.iter().enumerate().skip(1) {
                let expected = if name == "refract" && index == 2 {
                    &eta
                } else {
                    ty
                };
                if value.ty != *expected {
                    return Err(self.error(
                        call,
                        ctx,
                        format!("{name}参数类型必须严格匹配；refract的eta与向量元素同型"),
                    ));
                }
            }
            Ok(native_value(name, values, ty.clone()))
        })())
    }
}
