//! 所有阶段共用Entry/IOAttributes；阶段与builtin的合法组合仍由Naga唯一Owner判断。
use super::*;
impl Compiler<'_> {
    pub(super) fn collect_entries(&mut self) -> Result<()> {
        let definitions = self
            .functions
            .iter()
            .filter(|(_, d)| !d.standard)
            .map(|(n, d)| (n.clone(), d.clone()))
            .collect::<Vec<_>>();
        let ctx = Context::default();
        for (name, definition) in definitions {
            let f = &definition.ast;
            if f.decorator_list.is_empty() {
                continue;
            }
            let [ast::Expr::Call(decorator)] = f.decorator_list.as_slice() else {
                return Err(self.error(
                    f,
                    &ctx,
                    "Module入口使用一个@compute/@vertex()/@fragment()装饰器",
                ));
            };
            let ast::Expr::Name(kind) = decorator.func.as_ref() else {
                return Err(self.error(decorator, &ctx, "未知入口装饰器"));
            };
            if !decorator.args.is_empty() {
                return Err(self.error(decorator, &ctx, "阶段装饰器只接受静态命名参数"));
            }
            let stage = match kind.id.as_str() {
                "compute" => EntryStage::Compute,
                "vertex" => EntryStage::Vertex,
                "fragment" => EntryStage::Fragment,
                _ => return Err(self.error(decorator, &ctx, "未知入口装饰器")),
            };
            let metadata = self.declaration_keywords(decorator, &ctx)?;
            self.declaration_keys(
                decorator,
                &ctx,
                &metadata,
                if stage == EntryStage::Compute {
                    &["workgroup_size"]
                } else {
                    &[]
                },
            )?;
            let size = if stage == EntryStage::Compute {
                let shape =
                    self.required_declaration(decorator, &ctx, &metadata, "workgroup_size")?;
                self.workgroup_size(shape)?
            } else {
                Default::default()
            };
            let mut arguments = Vec::new();
            for parameter in Self::parameters(&f.args) {
                if parameter.default.is_some() {
                    return Err(self.error(&parameter.def, &ctx, "入口IO参数不接受默认值"));
                }
                let annotation =
                    parameter.def.annotation.as_deref().ok_or_else(|| {
                        self.error(&parameter.def, &ctx, "入口参数必须有IO类型注解")
                    })?;
                arguments.push(self.io_annotation(annotation, &ctx)?);
            }
            let result = f
                .returns
                .as_deref()
                .map(|a| self.io_annotation(a, &ctx))
                .transpose()?;
            self.entries.insert(
                name,
                Entry {
                    stage,
                    workgroup_size: size,
                    arguments,
                    result,
                },
            );
        }
        Ok(())
    }

    fn workgroup_size(&mut self, shape: &ast::Expr) -> Result<[String; 3]> {
        let mut context = Context {
            constant: true,
            creation_overrides: true,
            ..Default::default()
        };
        let ast::Expr::Tuple(tuple) = shape else {
            return Err(self.error(shape, &context, "workgroup_size须为固定三元组"));
        };
        let [x, y, z] = tuple.elts.as_slice() else {
            return Err(self.error(shape, &context, "workgroup_size须为固定三元组"));
        };
        let (x, x_type) = self.workgroup_axis(x, &mut context)?;
        let (y, y_type) = self.workgroup_axis(y, &mut context)?;
        let (z, z_type) = self.workgroup_axis(z, &mut context)?;
        let mut types = [x_type, y_type, z_type].into_iter().flatten();
        if let Some(first) = types.next()
            && types.any(|ty| ty != first)
        {
            return Err(self.error(shape, &context, "workgroup_size三个维度须共用i32或u32"));
        }
        Ok([x, y, z])
    }

    /// 正整数字面量保留原无后缀WGSL；其它表达式由共享Core做创建期求值。
    fn workgroup_axis(
        &mut self,
        axis: &ast::Expr,
        context: &mut Context,
    ) -> Result<(String, Option<Scalar>)> {
        if matches!(axis, ast::Expr::Constant(value) if matches!(value.value, ast::Constant::Int(_)))
        {
            let v = self.declaration_u32(axis, context)?;
            if v == 0 {
                return Err(self.error(axis, context, "workgroup_size三个维度必须大于零"));
            }
            let ty = i32::try_from(v).is_err().then_some(Scalar::U32);
            return Ok((v.to_string(), ty));
        }
        let value = self.expr(axis, context)?;
        if value.stage != ValueStage::Runtime
            && context.lines.is_empty()
            && let Ty::Scalar(scalar @ (Scalar::I32 | Scalar::U32)) = value.ty
        {
            return Ok((value.code, Some(scalar)));
        }
        Err(self.error(axis, context, "workgroup_size须为i32或u32创建期表达式"))
    }
}
