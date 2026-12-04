//! 语句保真实顺序、提前返回和控制流，不把动态操作静态展开。
use super::*;
impl Compiler<'_> {
    pub(super) fn block(&mut self, body: &[ast::Stmt], ctx: &mut Context) -> Result<Flow> {
        for s in body {
            self.tick(s, ctx)?;
            let flow = match s {
                ast::Stmt::Assign(a) => {
                    let mut value = self.expr(&a.value, ctx)?;
                    if a.targets.len() > 1 && !matches!(value.ty, Ty::Symbol(_) | Ty::Void) {
                        let temporary = self.fresh();
                        self.emit(ctx, s, format!("let {temporary} = {};", value.code));
                        value.code = temporary;
                    }
                    for target in &a.targets {
                        self.assign(target, ctx, value.clone(), None)?
                    }
                    Flow::Continue
                }
                ast::Stmt::AnnAssign(a) => {
                    let ty = self.value_annotation(&a.annotation, ctx)?;
                    if let Some(v) = a.value.as_deref() {
                        let value = self.expr(v, ctx)?;
                        self.assign(&a.target, ctx, value, Some(ty))?
                    } else {
                        self.declare(&a.target, ctx, ty)?;
                    }
                    Flow::Continue
                }
                ast::Stmt::AugAssign(a) => {
                    let target = self.place(&a.target, ctx)?;
                    // Python AugAssign先固定地址及旧值，再计算可修改同一内存的RHS。
                    let previous = if self.target == LoweringTarget::Module {
                        let name = self.fresh();
                        self.emit(ctx, s, format!("let {name} = {};", target.code));
                        Value::new(name, target.ty.clone())
                    } else {
                        target.clone()
                    };
                    let rhs = self.expr(&a.value, ctx)?;
                    let value = self.binary(s, ctx, &a.op, previous, rhs)?;
                    let value = self.coerce(s, ctx, value, &target.ty)?;
                    self.emit(ctx, s, format!("{} = {};", target.code, value.code));
                    Flow::Continue
                }
                ast::Stmt::Return(r) => {
                    let value = if let Some(v) = r.value.as_deref() {
                        self.expr(v, ctx)?
                    } else {
                        Value::new("", Ty::Void)
                    };
                    if value.ty.abstract_float() {
                        return Err(self.error(s, ctx, "抽象浮点不能作为函数返回值，请显式物化"));
                    }
                    let index = ctx.lines.len();
                    self.emit(ctx, s, "return;");
                    ctx.returns.push((index, value));
                    Flow::Return
                }
                ast::Stmt::If(i) => self.if_statement(i, ctx)?,
                ast::Stmt::For(f) => {
                    self.for_statement(f, ctx)?;
                    Flow::Continue
                }
                ast::Stmt::While(w) => {
                    self.while_statement(w, ctx)?;
                    Flow::Continue
                }
                ast::Stmt::Break(_) | ast::Stmt::Continue(_) => {
                    if ctx.loops == 0 {
                        return Err(self.error(s, ctx, "break/continue必须位于循环体内"));
                    }
                    if matches!(s, ast::Stmt::Break(_))
                        && let Some(Some(flag)) = ctx.break_flags.last()
                    {
                        self.emit(ctx, s, format!("{flag} = false;"));
                    }
                    self.emit(
                        ctx,
                        s,
                        if matches!(s, ast::Stmt::Break(_)) {
                            "break;"
                        } else {
                            "continue;"
                        },
                    );
                    Flow::Break
                }
                ast::Stmt::Expr(e) if matches!(&*e.value,ast::Expr::Constant(c) if matches!(c.value,ast::Constant::Str(_))) => {
                    Flow::Continue
                }
                ast::Stmt::Expr(e) => {
                    let value = self.expr(&e.value, ctx)?;
                    if value.ty.abstract_float() {
                        return Err(self.error(s, ctx, "抽象浮点须在模块创建期使用"));
                    }
                    Flow::Continue
                }
                ast::Stmt::Global(_) => Flow::Continue,
                ast::Stmt::Assert(_) if self.target == LoweringTarget::Module => Flow::Continue,
                ast::Stmt::Pass(_) => Flow::Continue,
                _ => return Err(self.error(s, ctx, "此Python语句不具备当前着色执行语义")),
            };
            if flow != Flow::Continue {
                return Ok(flow);
            }
        }
        Ok(Flow::Continue)
    }
}
