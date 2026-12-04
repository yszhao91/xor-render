//! Private全局沿原声明目录；初值只能是可构造定义期常量，不建立宿主变量。
use super::super::*;
impl Compiler<'_> {
    pub(in crate::python::lowering) fn private_declaration(
        &mut self,
        target: &ast::Expr,
        call: &ast::ExprCall,
        ty: Ty,
        ctx: &Context,
    ) -> Result<()> {
        let ast::Expr::Name(name) = target else {
            return Err(self.error(target, ctx, "private声明需要简单名称"));
        };
        if !self.copyable_type(&ty) {
            return Err(self.error(
                target,
                ctx,
                "private需要可构造类型，不能含atomic/pointer/runtime数组/handle",
            ));
        }
        if !call.keywords.is_empty() || call.args.len() > 1 {
            return Err(self.error(call, ctx, "private只接受可选typed常量初值"));
        }
        let initializer = if let Some(initial) = call.args.first() {
            let mut constant = Context {
                constant: true,
                ..Default::default()
            };
            let value = self.expr(initial, &mut constant)?;
            if !constant.lines.is_empty() {
                return Err(self.error(initial, ctx, "private初值必须是定义期常量"));
            }
            let value = self.coerce(initial, ctx, value, &ty)?;
            format!(" = {}", value.code)
        } else {
            String::new()
        };
        self.global_lines.push(Line {
            text: format!("var<private> {}: {}{initializer};", name.id, ty.wgsl()),
            offset: target.start().to_usize(),
            standard: false,
        });
        self.globals.insert(
            name.id.to_string(),
            Global {
                value: Value::new(name.id.to_string(), ty),
                reference: Some(Reference {
                    space: Space::Private,
                    access: Access::ReadWrite,
                }),
                override_value: false,
            },
        );
        Ok(())
    }
}
