//! Handle binding沿原global目录与来源发射；没有第二资源银行。
use super::super::*;
impl Compiler<'_> {
    pub(in crate::python::lowering) fn resource_declaration(
        &mut self,
        target: &ast::Expr,
        call: &ast::ExprCall,
        annotation: &ast::Expr,
        ctx: &Context,
    ) -> Result<()> {
        let ast::Expr::Name(name) = target else {
            return Err(self.error(target, ctx, "资源声明须为简单名称"));
        };
        let ty = self.annotation(annotation, ctx)?;
        if !matches!(ty, Ty::Resource(_)) {
            return Err(self.error(
                annotation,
                ctx,
                "resource声明需要texture或sampler handle类型",
            ));
        }
        let metadata = self.declaration_keywords(call, ctx)?;
        self.declaration_keys(call, ctx, &metadata, &["group", "binding"])?;
        if !call.args.is_empty() {
            return Err(self.error(call, ctx, "resource只接受group/binding静态命名参数"));
        }
        let group = self.declaration_u32(
            self.required_declaration(call, ctx, &metadata, "group")?,
            ctx,
        )?;
        let binding = self.declaration_u32(
            self.required_declaration(call, ctx, &metadata, "binding")?,
            ctx,
        )?;
        self.global_lines.push(Line {
            text: format!(
                "@group({group}) @binding({binding}) var {}: {};",
                name.id,
                ty.wgsl()
            ),
            offset: target.start().to_usize(),
            standard: false,
        });
        self.globals.insert(
            name.id.to_string(),
            Global {
                value: Value::new(name.id.to_string(), ty),
                reference: None,
                override_value: false,
            },
        );
        Ok(())
    }
}
