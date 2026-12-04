//! Python global只选择原模块内存，词法先声明规则不依赖执行是否到达该语句。
use super::super::*;
fn expression(e: &ast::Expr, names: &mut BTreeSet<String>) {
    match e {
        ast::Expr::Name(n) => {
            names.insert(n.id.to_string());
        }
        ast::Expr::BinOp(b) => {
            expression(&b.left, names);
            expression(&b.right, names);
        }
        ast::Expr::UnaryOp(u) => expression(&u.operand, names),
        ast::Expr::BoolOp(b) => b.values.iter().for_each(|e| expression(e, names)),
        ast::Expr::Compare(c) => {
            expression(&c.left, names);
            c.comparators.iter().for_each(|e| expression(e, names));
        }
        ast::Expr::Call(c) => {
            expression(&c.func, names);
            c.args.iter().for_each(|e| expression(e, names));
            c.keywords.iter().for_each(|k| expression(&k.value, names));
        }
        ast::Expr::Attribute(a) => expression(&a.value, names),
        ast::Expr::Subscript(s) => {
            expression(&s.value, names);
            expression(&s.slice, names);
        }
        ast::Expr::Tuple(t) => t.elts.iter().for_each(|e| expression(e, names)),
        ast::Expr::List(t) => t.elts.iter().for_each(|e| expression(e, names)),
        ast::Expr::IfExp(i) => {
            expression(&i.test, names);
            expression(&i.body, names);
            expression(&i.orelse, names);
        }
        _ => (),
    }
}
impl Compiler<'_> {
    pub(in crate::python::lowering) fn collect_globals(
        &self,
        body: &[ast::Stmt],
        names: &mut BTreeSet<String>,
        seen: &mut BTreeSet<String>,
        ctx: &Context,
    ) -> Result<()> {
        for s in body {
            match s {
                ast::Stmt::Global(g) => {
                    if self.target != LoweringTarget::Module {
                        return Err(self.error(s, ctx, "global写回只属于Module内存语义"));
                    }
                    for name in &g.names {
                        if seen.contains(name.as_str()) {
                            return Err(self.error(
                                s,
                                ctx,
                                "global声明必须先于该名称的使用/赋值，且不能与参数冲突",
                            ));
                        }
                        if !self.globals.contains_key(name.as_str()) {
                            return Err(self.error(s, ctx, "global必须引用已有模块内存变量"));
                        }
                        names.insert(name.to_string());
                    }
                }
                ast::Stmt::If(i) => {
                    expression(&i.test, seen);
                    self.collect_globals(&i.body, names, seen, ctx)?;
                    self.collect_globals(&i.orelse, names, seen, ctx)?;
                }
                ast::Stmt::For(f) => {
                    expression(&f.iter, seen);
                    expression(&f.target, seen);
                    self.collect_globals(&f.body, names, seen, ctx)?;
                    self.collect_globals(&f.orelse, names, seen, ctx)?;
                }
                ast::Stmt::While(w) => {
                    expression(&w.test, seen);
                    self.collect_globals(&w.body, names, seen, ctx)?;
                    self.collect_globals(&w.orelse, names, seen, ctx)?;
                }
                ast::Stmt::Assign(a) => {
                    expression(&a.value, seen);
                    a.targets.iter().for_each(|e| expression(e, seen));
                }
                ast::Stmt::AnnAssign(a) => {
                    expression(&a.target, seen);
                    if let Some(v) = a.value.as_deref() {
                        expression(v, seen)
                    }
                }
                ast::Stmt::AugAssign(a) => {
                    expression(&a.target, seen);
                    expression(&a.value, seen);
                }
                ast::Stmt::Expr(e) => expression(&e.value, seen),
                ast::Stmt::Return(r) => {
                    if let Some(v) = r.value.as_deref() {
                        expression(v, seen)
                    }
                }
                _ => (),
            }
        }
        Ok(())
    }
}
