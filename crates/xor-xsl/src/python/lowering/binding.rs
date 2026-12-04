//! Python参数绑定只在前端发生；GPU函数只接收确定类型的有序实参。
use super::*;
impl Compiler<'_> {
    /// Python函数内赋值名称在整段函数内均为局部，不能借全局同名常量掩盖未赋值。
    pub(super) fn collect_bindings(body: &[ast::Stmt], names: &mut BTreeSet<String>) {
        fn target(expr: &ast::Expr, names: &mut BTreeSet<String>) {
            match expr {
                ast::Expr::Name(n) => {
                    names.insert(n.id.to_string());
                }
                ast::Expr::Tuple(t) => t.elts.iter().for_each(|e| target(e, names)),
                ast::Expr::List(t) => t.elts.iter().for_each(|e| target(e, names)),
                _ => (),
            }
        }
        for statement in body {
            match statement {
                ast::Stmt::Assign(a) => a.targets.iter().for_each(|e| target(e, names)),
                ast::Stmt::AnnAssign(a) => target(&a.target, names),
                ast::Stmt::AugAssign(a) => target(&a.target, names),
                ast::Stmt::For(f) => {
                    target(&f.target, names);
                    Self::collect_bindings(&f.body, names);
                    Self::collect_bindings(&f.orelse, names);
                }
                ast::Stmt::While(w) => {
                    Self::collect_bindings(&w.body, names);
                    Self::collect_bindings(&w.orelse, names);
                }
                ast::Stmt::If(i) => {
                    Self::collect_bindings(&i.body, names);
                    Self::collect_bindings(&i.orelse, names);
                }
                _ => (),
            }
        }
    }
    pub(super) fn parameters(args: &ast::Arguments) -> Vec<&ast::ArgWithDefault> {
        args.posonlyargs
            .iter()
            .chain(&args.args)
            .chain(&args.kwonlyargs)
            .collect()
    }
    pub(super) fn bind_arguments(
        &mut self,
        call: &ast::ExprCall,
        ctx: &mut Context,
        def: &Definition,
        positional: Vec<Value>,
    ) -> Result<Vec<Value>> {
        let args = &def.ast.args;
        let parameters = Self::parameters(args);
        let positional_count = args.posonlyargs.len() + args.args.len();
        if positional.len() > positional_count {
            return Err(self.error(call, ctx, "函数位置实参数量超出签名"));
        }
        let mut values = vec![None; parameters.len()];
        for (i, value) in positional.into_iter().enumerate() {
            values[i] = Some(value);
        }
        for keyword in &call.keywords {
            let name = keyword
                .arg
                .as_ref()
                .ok_or_else(|| self.error(call, ctx, "GPU函数不接受**展开"))?;
            let i = parameters
                .iter()
                .position(|p| p.def.arg == *name)
                .ok_or_else(|| self.error(keyword, ctx, format!("未知命名参数{name}")))?;
            if i < args.posonlyargs.len() {
                return Err(self.error(keyword, ctx, "位置专用参数不能按名字传入"));
            }
            if values[i].is_some() {
                return Err(self.error(keyword, ctx, "同一参数重复传入"));
            }
            values[i] = Some(self.expr(&keyword.value, ctx)?);
        }
        let mut result = Vec::new();
        for (parameter, value) in parameters.into_iter().zip(values) {
            let value = match value {
                Some(v) => v,
                None => {
                    let default = parameter.default.as_deref().ok_or_else(|| {
                        self.error(call, ctx, format!("缺少参数{}", parameter.def.arg))
                    })?;
                    let mut definition = Context {
                        standard: def.standard,
                        constant: true,
                        ..Default::default()
                    };
                    let value = self.expr(default, &mut definition)?;
                    ctx.lines.extend(definition.lines);
                    value
                }
            };
            let value = if let Some(annotation) = parameter.def.annotation.as_deref() {
                let definition = Context {
                    standard: def.standard,
                    ..Default::default()
                };
                let annotation = self.value_annotation(annotation, &definition)?;
                self.coerce(call, ctx, value, &annotation)?
            } else {
                value
            };
            result.push(value);
        }
        Ok(result)
    }
}
