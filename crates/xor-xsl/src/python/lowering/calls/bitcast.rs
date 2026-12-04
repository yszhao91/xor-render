//! Python方括号只是类型实参语法；数值位转换仍由共同Naga执行。
use super::*;
impl Compiler<'_> {
    pub(super) fn generic_bitcast(
        &mut self,
        call: &ast::ExprCall,
        ctx: &mut Context,
    ) -> Result<Value> {
        let ast::Expr::Subscript(template) = call.func.as_ref() else {
            unreachable!()
        };
        if !matches!(template.value.as_ref(), ast::Expr::Name(n) if n.id.as_str()=="bitcast") {
            return Err(self.error(call, ctx, "仅bitcast支持显式类型实参调用"));
        }
        if self.functions.contains_key("bitcast") {
            return Err(self.error(call, ctx, "用户同名函数不是泛型内建，请使用普通命名调用"));
        }
        if call.args.len() != 1 || !call.keywords.is_empty() {
            return Err(self.error(call, ctx, "bitcast需要一个类型实参和一个位置值实参"));
        }
        let target = self.annotation(&template.slice, ctx)?;
        let valid = |ty: &Ty| {
            matches!(
                ty,
                Ty::Scalar(Scalar::F16 | Scalar::F32 | Scalar::I32 | Scalar::U32)
                    | Ty::Vector(Scalar::F16 | Scalar::F32 | Scalar::I32 | Scalar::U32, 2..=4)
            )
        };
        if !valid(&target) {
            return Err(self.error(call, ctx, "bitcast目标需要f16/f32/i32/u32标量或vec2/3/4"));
        }
        let value = self.expr(&call.args[0], ctx)?;
        if !valid(&value.ty)
            || (value.ty.scalar() != Some(Scalar::F16)
                && target.scalar() != Some(Scalar::F16)
                && value.ty.width() != target.width())
        {
            return Err(self.error(call, ctx, "bitcast源须为数值，32位位转换的向量形状须一致"));
        }
        Ok(Value::new(
            format!("bitcast<{}>({})", target.wgsl(), value.code),
            target,
        )
        .with_stage(value.stage))
    }
}
