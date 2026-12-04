//! range/while生成真实GPU循环；continue由for continuing更新，不复制展开循环体。
use super::*;
impl Compiler<'_> {
    pub(super) fn for_statement(&mut self, s: &ast::StmtFor, ctx: &mut Context) -> Result<()> {
        let ast::Expr::Call(call) = s.iter.as_ref() else {
            return Err(self.error(s, ctx, "GPU for使用range"));
        };
        if !matches!(&*call.func,ast::Expr::Name(n) if n.id.as_str()=="range")
            || !call.keywords.is_empty()
            || !(1..=3).contains(&call.args.len())
        {
            return Err(self.error(s, ctx, "range接受1至3个整数参数"));
        }
        let values = call
            .args
            .iter()
            .map(|e| self.expr(e, ctx))
            .collect::<Result<Vec<_>>>()?;
        if values.iter().any(|v| !v.ty.integer()) {
            return Err(self.error(s, ctx, "range边界必须为i32/u32整数"));
        }
        let (start, end, step) = match values.as_slice() {
            [end] => (
                Value::new(format!("{}(0)", end.ty.wgsl()), end.ty.clone()),
                end.clone(),
                1,
            ),
            [a, b] => (a.clone(), b.clone(), 1),
            [a, b, step] => (
                a.clone(),
                b.clone(),
                step.integer
                    .ok_or_else(|| self.error(s, ctx, "range步长须为非零编译期整数，边界可动态"))?,
            ),
            _ => unreachable!(),
        };
        if step == 0 {
            return Err(self.error(s, ctx, "range步长不能为零"));
        }
        let ty = join(&start.ty, &end.ty)
            .filter(Ty::integer)
            .ok_or_else(|| self.error(s, ctx, "range有符号/无符号边界须显式统一"))?;
        if ty == Ty::Scalar(Scalar::U32) && step < 0 {
            return Err(self.error(s, ctx, "负步长range使用i32边界"));
        }
        if ty == Ty::Scalar(Scalar::I32) && i32::try_from(step).is_err() {
            return Err(self.error(s, ctx, "i32 range步长必须可表示为i32"));
        }
        let start = self.coerce(s, ctx, start, &ty)?;
        let end = self.coerce(s, ctx, end, &ty)?;
        let before = ctx.scope.clone();
        let completed = self.loop_flag(s, ctx, !s.orelse.is_empty());
        let end_name = self.fresh();
        self.emit(ctx, s, format!("let {end_name} = {};", end.code));
        let iteration = self.fresh();
        let suffix = if ty == Ty::Scalar(Scalar::U32) {
            "u"
        } else {
            "i"
        };
        self.emit(
            ctx,
            s,
            format!(
                "{{ var {iteration}: {} = {}; loop {{",
                ty.wgsl(),
                start.code
            ),
        );
        self.emit(
            ctx,
            s,
            format!(
                "if (!({iteration} {} {end_name})) {{ break; }}",
                if step > 0 { "<" } else { ">" }
            ),
        );
        self.assign(&s.target, ctx, Value::new(&iteration, ty), None)?;
        ctx.loops += 1;
        ctx.break_flags.push(completed.clone());
        self.block(&s.body, ctx)?;
        ctx.break_flags.pop();
        ctx.loops -= 1;
        // 先在无符号距离域判断最后一步，避免i32/u32越界后回绕成为死循环。
        let done = self.fresh();
        let distance = if step > 0 {
            format!("u32({end_name}) - u32({iteration})")
        } else {
            format!("u32({iteration}) - u32({end_name})")
        };
        self.emit(
            ctx,
            s,
            format!(
                "continuing {{ let {done} = ({distance}) <= {}u;",
                step.unsigned_abs()
            ),
        );
        let increment = if step == i64::from(i32::MIN) {
            "(-2147483647i - 1i)".to_string()
        } else {
            format!("{step}{suffix}")
        };
        self.emit(
            ctx,
            s,
            format!("if (!{done}) {{ {iteration} += {increment}; }} break if {done}; }}"),
        );
        self.emit(ctx, s, "}}");
        Self::restore_loop_scope(ctx, before);
        self.loop_else(s, ctx, completed, &s.orelse)?;
        Ok(())
    }
    pub(super) fn while_statement(&mut self, s: &ast::StmtWhile, ctx: &mut Context) -> Result<()> {
        let before = ctx.scope.clone();
        let completed = self.loop_flag(s, ctx, !s.orelse.is_empty());
        self.emit(ctx, s, "loop {");
        let condition = self.expr(&s.test, ctx)?;
        self.boolean(s, ctx, &condition)?;
        self.emit(ctx, s, format!("if (!({})) {{ break; }}", condition.code));
        ctx.loops += 1;
        ctx.break_flags.push(completed.clone());
        self.block(&s.body, ctx)?;
        ctx.break_flags.pop();
        ctx.loops -= 1;
        self.emit(ctx, s, "}");
        Self::restore_loop_scope(ctx, before);
        self.loop_else(s, ctx, completed, &s.orelse)?;
        Ok(())
    }
    fn loop_flag(&mut self, at: &impl Ranged, ctx: &mut Context, needed: bool) -> Option<String> {
        needed.then(|| {
            let flag = self.fresh();
            self.emit(ctx, at, format!("var {flag}: bool = true;"));
            flag
        })
    }
    fn loop_else(
        &mut self,
        at: &impl Ranged,
        ctx: &mut Context,
        flag: Option<String>,
        body: &[ast::Stmt],
    ) -> Result<()> {
        if let Some(flag) = flag {
            let before = ctx.scope.clone();
            self.emit(ctx, at, format!("if ({flag}) {{"));
            self.block(body, ctx)?;
            self.emit(ctx, at, "}");
            // break路径不会执行else；后继只能读取进入循环前已确定赋值的变量。
            Self::restore_loop_scope(ctx, before);
        }
        Ok(())
    }
}
