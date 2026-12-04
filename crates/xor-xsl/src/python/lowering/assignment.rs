//! 局部存储统一声明，确定赋值由路径scope维护，不借零初始化掩盖未赋值读取。
use super::*;
impl Compiler<'_> {
    pub(super) fn declare(
        &mut self,
        target: &ast::Expr,
        ctx: &mut Context,
        ty: Ty,
    ) -> Result<Value> {
        if matches!(ty, Ty::Pointer(_) | Ty::Atomic(_)) {
            return Err(self.error(
                target,
                ctx,
                "pointer需要不可变初值，atomic对象不能声明为局部值",
            ));
        }
        if matches!(ty, Ty::Resource(_)) {
            return Err(self.error(
                target,
                ctx,
                "handle不是可构造局部变量，只能声明binding或作为helper参数",
            ));
        }
        if self.runtime_type(&ty) {
            return Err(self.error(target, ctx, "runtime数组及unsized结构不能声明为局部变量"));
        }
        let ast::Expr::Name(n) = target else {
            return Err(self.error(target, ctx, "类型声明须为局部变量名称"));
        };
        if let Some(old) = ctx.locals.get(n.id.as_str()) {
            if old.ty != ty {
                return Err(self.error(target, ctx, "同一局部变量不能重复声明为不同类型"));
            }
            return Ok(old.clone());
        }
        let value = Value::new(self.fresh(), ty);
        ctx.locals.insert(n.id.to_string(), value.clone());
        Ok(value)
    }
    pub(super) fn assign(
        &mut self,
        target: &ast::Expr,
        ctx: &mut Context,
        value: Value,
        annotation: Option<Ty>,
    ) -> Result<()> {
        if matches!(value.ty, Ty::WorkgroupArray(..)) {
            return Err(self.error(
                target,
                ctx,
                "override工作组数组只能按下标读写，不能按值复制",
            ));
        }
        if self.runtime_type(&value.ty) || annotation.as_ref().is_some_and(|t| self.runtime_type(t))
        {
            return Err(self.error(
                target,
                ctx,
                "runtime数组及含runtime数组的结构不能复制为局部值",
            ));
        }
        if let ast::Expr::Name(n) = target {
            if ctx.global_names.contains(n.id.as_str()) {
                if annotation.is_some() {
                    return Err(self.error(target, ctx, "global名称不能在函数内重新作类型声明"));
                }
                let place = self.place(target, ctx)?;
                let value = self.coerce(target, ctx, value, &place.ty)?;
                self.emit(ctx, target, format!("{} = {};", place.code, value.code));
                return Ok(());
            }
            let ty = annotation.unwrap_or_else(|| {
                ctx.locals
                    .get(n.id.as_str())
                    .map_or_else(|| value.ty.clone(), |v| v.ty.clone())
            });
            if ty.unnameable() {
                return self.assign_unnameable(target, n.id.as_str(), ctx, value, &ty);
            }
            if matches!(ty, Ty::Pointer(_)) {
                if ctx.scope.contains_key(n.id.as_str()) || ctx.locals.contains_key(n.id.as_str()) {
                    return Err(self.error(target, ctx, "pointer绑定不可重新赋值"));
                }
                let value = self.coerce(target, ctx, value, &ty)?;
                let code = self.fresh();
                self.emit(ctx, target, format!("let {code} = {};", value.code));
                ctx.scope.insert(n.id.to_string(), Value::new(code, ty));
                return Ok(());
            }
            let local = self.declare(target, ctx, ty.clone())?;
            let value = self.coerce(target, ctx, value, &ty)?;
            if matches!(ty, Ty::Void) {
                return Err(self.error(target, ctx, "void函数调用不能赋给局部变量"));
            }
            if matches!(ty, Ty::Symbol(_)) {
                ctx.scope.insert(n.id.to_string(), value);
            } else {
                self.emit(ctx, target, format!("{} = {};", local.code, value.code));
                ctx.scope.insert(n.id.to_string(), local);
            }
            return Ok(());
        }
        if let ast::Expr::Tuple(t) = target {
            let Ty::Array(element, count) = &value.ty else {
                return Err(self.error(target, ctx, "解构只接受固定数组"));
            };
            if *count != t.elts.len() {
                return Err(self.error(target, ctx, "解构元素数量不匹配"));
            }
            let temporary = self.fresh();
            self.emit(ctx, target, format!("let {temporary} = {};", value.code));
            for (i, item) in t.elts.iter().enumerate() {
                self.assign(
                    item,
                    ctx,
                    Value::new(format!("{temporary}[{i}u]"), *element.clone()),
                    None,
                )?
            }
            return Ok(());
        }
        let local = self.place(target, ctx)?;
        let value = self.coerce(target, ctx, value, &local.ty)?;
        self.emit(ctx, target, format!("{} = {};", local.code, value.code));
        Ok(())
    }
    pub(super) fn place(&mut self, e: &ast::Expr, ctx: &mut Context) -> Result<Value> {
        let place = self.reference_place(e, ctx)?;
        self.require_writable(e, ctx, &place)?;
        Ok(place.value)
    }
}
