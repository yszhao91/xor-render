//! Module扩展只读取静态声明；最终权限仍由共同Core/真实Device分别验证。
use super::*;
impl Compiler<'_> {
    pub(in crate::python::lowering) fn is_enable(statement: &ast::Stmt) -> bool {
        matches!(statement, ast::Stmt::Expr(e) if matches!(e.value.as_ref(),
            ast::Expr::Call(c) if matches!(c.func.as_ref(), ast::Expr::Name(n) if n.id.as_str()=="enable")))
    }
    pub(in crate::python::lowering) fn collect_directives(
        &mut self,
        suite: &[ast::Stmt],
    ) -> Result<()> {
        let mut declared = false;
        for statement in suite {
            if !Self::is_enable(statement) {
                if !matches!(statement, ast::Stmt::ImportFrom(_))
                    && !matches!(statement, ast::Stmt::Expr(e) if matches!(e.value.as_ref(),
                        ast::Expr::Constant(c) if matches!(c.value, ast::Constant::Str(_))))
                {
                    declared = true;
                }
                continue;
            }
            let ctx = Context::default();
            if self.target != LoweringTarget::Module || declared {
                return Err(self.error(statement, &ctx, "enable只允许位于Module所有声明之前"));
            }
            let ast::Stmt::Expr(e) = statement else {
                unreachable!()
            };
            let ast::Expr::Call(call) = e.value.as_ref() else {
                unreachable!()
            };
            let [extension] = call.args.as_slice() else {
                return Err(self.error(call, &ctx, "enable需要且仅接受一个静态扩展名"));
            };
            if !call.keywords.is_empty() || self.declaration_string(extension, &ctx)? != "f16" {
                return Err(self.error(call, &ctx, "本片enable仅支持静态f16扩展声明"));
            }
            if !self.directive_lines.is_empty() {
                return Err(self.error(call, &ctx, "f16扩展声明重复"));
            }
            self.directive_lines.push(Line {
                text: "enable f16;".into(),
                offset: call.start().to_usize(),
                standard: false,
            });
        }
        Ok(())
    }
}
