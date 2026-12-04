//! select为WGSL急切求值内建，与Python条件表达式的惰性分支不同。
use super::*;
impl Compiler<'_> {
    pub(super) fn select_math(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        values: &[Value],
    ) -> Option<Result<Value>> {
        if name != "select" {
            return None;
        }
        Some((|| {
            if values.len() != 3 {
                return Err(self.error(call, ctx, "select需要3个位置实参"));
            }
            let ty = &values[0].ty;
            if !matches!(ty, Ty::Scalar(_) | Ty::Vector(_, 2..=4)) || values[1].ty != *ty {
                return Err(self.error(call, ctx, "select的两个值需要严格同型的标量或向量"));
            }
            let condition = &values[2].ty;
            let valid = condition == &Ty::Scalar(Scalar::Bool)
                || matches!((ty,condition),(Ty::Vector(_,a),Ty::Vector(Scalar::Bool,b)) if a==b);
            if !valid {
                return Err(self.error(call, ctx, "select条件需要bool或同维度bool向量"));
            }
            Ok(native_value(name, values, ty.clone()))
        })())
    }
}
