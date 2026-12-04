//! 分支与短路保真实运行路径；跨分支的新变量只在所有后继路径赋值后可见。
use super::*;
impl Compiler<'_> {
    pub(super) fn if_statement(&mut self, s: &ast::StmtIf, ctx: &mut Context) -> Result<Flow> {
        let condition = self.expr(&s.test, ctx)?;
        self.boolean(s, ctx, &condition)?;
        let before = ctx.scope.clone();
        self.emit(ctx, s, format!("if ({}) {{", condition.code));
        let yes = self.block(&s.body, ctx)?;
        let yes_scope = ctx.scope.clone();
        self.emit(ctx, s, "} else {");
        ctx.scope = before.clone();
        let no = self.block(&s.orelse, ctx)?;
        let no_scope = ctx.scope.clone();
        self.emit(ctx, s, "}");
        ctx.scope = match (yes == Flow::Continue, no == Flow::Continue) {
            (true, true) => yes_scope
                .into_iter()
                .filter(|(k, v)| no_scope.get(k).is_some_and(|n| n.ty == v.ty))
                .collect(),
            (true, false) => yes_scope,
            (false, true) => no_scope,
            (false, false) => before.clone(),
        };
        ctx.scope.retain(|name, value| {
            !matches!(value.ty, Ty::Pointer(_))
                || before.get(name).is_some_and(|old| old.code == value.code)
        });
        Self::keep_anonymous_scope(ctx, &before);
        Ok(if yes == Flow::Return && no == Flow::Return {
            Flow::Return
        } else if yes != Flow::Continue && no != Flow::Continue {
            Flow::Break
        } else {
            Flow::Continue
        })
    }
    pub(super) fn conditional(&mut self, e: &ast::ExprIfExp, ctx: &mut Context) -> Result<Value> {
        let test = self.expr(&e.test, ctx)?;
        self.boolean(e, ctx, &test)?;
        let start = ctx.lines.len();
        let yes = self.expr(&e.body, ctx)?;
        let yes_lines = ctx.lines.split_off(start);
        let no = self.expr(&e.orelse, ctx)?;
        let no_lines = ctx.lines.split_off(start);
        let ty =
            join(&yes.ty, &no.ty).ok_or_else(|| self.error(e, ctx, "条件表达式分支类型不匹配"))?;
        if ty.unnameable() {
            return Err(self.error(
                e,
                ctx,
                "匿名结果条件表达式需要跨分支合流，暂不支持；请先在外层以真实结果初始化",
            ));
        }
        if matches!(
            ty,
            Ty::Symbol(_) | Ty::Void | Ty::Resource(_) | Ty::Pointer(_)
        ) {
            return Err(self.error(
                e,
                ctx,
                "条件表达式须产生真实GPU值，不能动态选择资源名或void",
            ));
        }
        let yes = self.coerce(e, ctx, yes, &ty)?;
        let no = self.coerce(e, ctx, no, &ty)?;
        let temp = self.fresh();
        self.emit(ctx, e, format!("var {temp}: {};", ty.wgsl()));
        self.emit(ctx, e, format!("if ({}) {{", test.code));
        ctx.lines.extend(yes_lines);
        self.emit(ctx, e, format!("{temp} = {};", yes.code));
        self.emit(ctx, e, "} else {");
        ctx.lines.extend(no_lines);
        self.emit(ctx, e, format!("{temp} = {};", no.code));
        self.emit(ctx, e, "}");
        Ok(Value::new(temp, ty))
    }
    pub(super) fn short_circuit(
        &mut self,
        e: &ast::ExprBoolOp,
        ctx: &mut Context,
    ) -> Result<Value> {
        let Some(first) = e.values.first() else {
            return Err(self.error(e, ctx, "空布尔表达式"));
        };
        let first = self.expr(first, ctx)?;
        self.boolean(e, ctx, &first)?;
        let temp = self.fresh();
        self.emit(ctx, e, format!("var {temp}: bool = {};", first.code));
        for rhs in e.values.iter().skip(1) {
            let start = ctx.lines.len();
            let value = self.expr(rhs, ctx)?;
            self.boolean(e, ctx, &value)?;
            let lines = ctx.lines.split_off(start);
            self.emit(
                ctx,
                e,
                format!(
                    "if ({}{temp}) {{",
                    if e.op == ast::BoolOp::Or { "!" } else { "" }
                ),
            );
            ctx.lines.extend(lines);
            self.emit(ctx, e, format!("{temp} = {};", value.code));
            self.emit(ctx, e, "}");
        }
        Ok(Value::new(temp, Ty::Scalar(Scalar::Bool)))
    }
}
