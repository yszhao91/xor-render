//! 断言在创建期求值，与渲染阶段的控制流及调用次数无关。
use super::*;

impl Compiler<'_> {
    pub(super) fn lower_const_assert(
        &mut self,
        assertion: &ast::StmtAssert,
        context: &mut Context,
    ) -> Result<()> {
        if let Some(message) = &assertion.msg {
            return Err(self.error(message.as_ref(), context, "着色常量断言不接受运行时消息"));
        }
        let value = self.expr(assertion.test.as_ref(), context)?;
        self.boolean(assertion.test.as_ref(), context, &value)?;
        if value.stage != ValueStage::Const || !context.lines.is_empty() {
            return Err(self.error(assertion, context, "着色断言须为模块可见的创建期常量"));
        }
        self.global_lines.push(Line {
            text: format!("const_assert {};", value.code),
            offset: assertion.start().to_usize(),
            standard: context.standard,
        });
        Ok(())
    }

    /// 全部作者函数（包括未被选择的 helper）先检查创建期断言，再降级实际阶段。
    pub(super) fn collect_function_assertions(&mut self, suite: &[ast::Stmt]) -> Result<()> {
        for statement in suite {
            let ast::Stmt::FunctionDef(function) = statement else {
                continue;
            };
            let mut assertions = Vec::new();
            collect(&function.body, &mut assertions);
            if assertions.is_empty() {
                continue;
            }
            let mut context = Context {
                constant: true,
                ..Default::default()
            };
            Self::collect_bindings(&function.body, &mut context.local_names);
            context.local_names.extend(
                Self::parameters(&function.args)
                    .into_iter()
                    .map(|p| p.def.arg.to_string()),
            );
            if let Some(value) = &function.args.vararg {
                context.local_names.insert(value.arg.to_string());
            }
            if let Some(value) = &function.args.kwarg {
                context.local_names.insert(value.arg.to_string());
            }
            for assertion in assertions {
                self.lower_const_assert(assertion, &mut context)?;
            }
        }
        Ok(())
    }
}

fn collect<'a>(body: &'a [ast::Stmt], found: &mut Vec<&'a ast::StmtAssert>) {
    for statement in body {
        let (then, otherwise) = match statement {
            ast::Stmt::Assert(assertion) => {
                found.push(assertion);
                continue;
            }
            ast::Stmt::If(node) => (&node.body, &node.orelse),
            ast::Stmt::While(node) => (&node.body, &node.orelse),
            ast::Stmt::For(node) => (&node.body, &node.orelse),
            _ => continue,
        };
        collect(then, found);
        collect(otherwise, found);
    }
}
