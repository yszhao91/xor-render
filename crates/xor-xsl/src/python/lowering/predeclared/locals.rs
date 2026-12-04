//! 匿名局部必须在真实初值执行处声明；作用域逃逸明确诊断，不提早执行CAS获取类型。
use super::super::*;

impl Compiler<'_> {
    pub(in crate::python::lowering) fn assign_unnameable(
        &mut self,
        target: &ast::Expr,
        name: &str,
        ctx: &mut Context,
        value: Value,
        ty: &Ty,
    ) -> Result<()> {
        let value = self.coerce(target, ctx, value, ty)?;
        let existing = ctx
            .scope
            .get(name)
            .filter(|v| ctx.locals.get(name).is_some_and(|l| l.code == v.code))
            .cloned();
        if let Some(local) = existing {
            self.emit(ctx, target, format!("{} = {};", local.code, value.code));
        } else {
            let local = Value::new(self.fresh(), ty.clone());
            self.emit(ctx, target, format!("var {} = {};", local.code, value.code));
            ctx.locals.insert(name.into(), local.clone());
            ctx.scope.insert(name.into(), local);
        }
        ctx.escaped_anonymous.remove(name);
        Ok(())
    }

    pub(in crate::python::lowering) fn restore_loop_scope(ctx: &mut Context, before: Scope) {
        for (name, value) in &ctx.scope {
            if value.ty.unnameable() && !before.contains_key(name) {
                ctx.escaped_anonymous.insert(name.clone());
            }
        }
        ctx.scope = before;
    }

    pub(in crate::python::lowering) fn keep_anonymous_scope(ctx: &mut Context, before: &Scope) {
        ctx.scope.retain(|name, value| {
            if !value.ty.unnameable() {
                return true;
            }
            let same = before
                .get(name)
                .is_some_and(|outer| outer.code == value.code);
            if !same {
                ctx.escaped_anonymous.insert(name.clone());
            }
            same
        });
    }
}
