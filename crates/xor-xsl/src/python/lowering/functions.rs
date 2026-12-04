//! 按实参类型单次实例化函数，保留GPU调用；调用图拒绝递归而非反复内联。
use super::*;
impl Compiler<'_> {
    pub(super) fn function(
        &mut self,
        name: &str,
        args: Vec<Value>,
        at: Option<(&ast::ExprCall, &Context)>,
        entry: bool,
    ) -> Result<(String, Ty)> {
        let key = (
            name.to_string(),
            args.iter().map(|v| v.ty.clone()).collect::<Vec<_>>(),
            self.mask_context,
        );
        if let Some(value) = self.instances.get(&key) {
            return Ok(value.clone());
        }
        let def = self.functions.get(name).cloned().ok_or_else(|| {
            at.map_or_else(
                || XslDiagnostic::at(self.source, self.filename, 0, "需要def material()入口"),
                |(a, c)| self.error(a, c, format!("未知函数{name}")),
            )
        })?;
        let f = &def.ast;
        let mut ctx = Context {
            standard: def.standard,
            ..Default::default()
        };
        if self.stack.iter().any(|s| s == name) {
            return Err(self.error(f, &ctx, "GPU函数调用图不允许递归"));
        }
        if self.stack.len() >= 64 || self.instances.len() + self.stack.len() >= 128 {
            return Err(self.error(f, &ctx, "函数深度或类型实例数量超额"));
        }
        let module_entry = entry && self.target == LoweringTarget::Module;
        let surface_entry = entry && self.target == LoweringTarget::Surface && !self.mask_context;
        let mask_entry = entry && self.target == LoweringTarget::Surface && self.mask_context;
        let entry_declaration = if module_entry {
            Some(
                self.entries
                    .get(name)
                    .cloned()
                    .ok_or_else(|| self.error(f, &ctx, "缺少真实阶段入口声明"))?,
            )
        } else {
            None
        };
        if (!f.decorator_list.is_empty() && !module_entry)
            || f.args.vararg.is_some()
            || f.args.kwarg.is_some()
        {
            return Err(self.error(f, &ctx, "着色函数不支持装饰器或可变参数"));
        }
        let parameters = Self::parameters(&f.args);
        let mut seen = parameters
            .iter()
            .map(|p| p.def.arg.to_string())
            .collect::<BTreeSet<_>>();
        let mut globals = BTreeSet::new();
        self.collect_globals(&f.body, &mut globals, &mut seen, &ctx)?;
        ctx.global_names = globals;
        Self::collect_bindings(&f.body, &mut ctx.local_names);
        ctx.local_names.retain(|n| !ctx.global_names.contains(n));
        ctx.local_names
            .extend(parameters.iter().map(|p| p.def.arg.to_string()));
        if parameters.len() != args.len() {
            return Err(self.error(f, &ctx, "函数实参数量与签名不匹配"));
        }
        if (surface_entry || mask_entry) && !args.is_empty() {
            return Err(self.error(
                f,
                &ctx,
                "material入口不接受显式参数；通过uv/param访问上下文",
            ));
        }
        let generated = if entry {
            if module_entry || mask_entry {
                name.into()
            } else {
                "material".into()
            }
        } else {
            self.fresh()
        };
        let mut signature = Vec::new();
        for (i, (parameter, value)) in parameters.into_iter().zip(args).enumerate() {
            let ty = if let Some(declaration) = &entry_declaration {
                declaration.arguments[i].ty.clone()
            } else if let Some(a) = parameter.def.annotation.as_deref() {
                self.value_annotation(a, &ctx)?
            } else {
                value.ty
            };
            if ty.unnameable() {
                return Err(self.error(
                    f,
                    &ctx,
                    "匿名内建结果没有可明示的WGSL签名；helper参数请传其标量/向量字段",
                ));
            }
            if self.runtime_type(&ty) {
                return Err(self.error(f, &ctx, "函数参数不能按值传递runtime数组或unsized结构"));
            }
            if !matches!(ty, Ty::Resource(_) | Ty::Pointer(_) | Ty::Symbol(_))
                && !self.copyable_type(&ty)
            {
                return Err(self.error(f, &ctx, "helper参数不能复制atomic/不可构造复合值"));
            }
            let name = parameter.def.arg.to_string();
            if ctx.scope.contains_key(&name) {
                return Err(self.error(f, &ctx, "函数参数重复"));
            }
            if matches!(ty, Ty::Symbol(_)) {
                ctx.scope.insert(name, Value::new("", ty));
                continue;
            }
            let incoming = if self.target == LoweringTarget::Module {
                self.fresh()
            } else {
                format!("xa{i}")
            };
            let local = Value::new(self.fresh(), ty.clone());
            let attribute = entry_declaration
                .as_ref()
                .map_or_else(String::new, |d| d.arguments[i].attributes.wgsl());
            signature.push(format!("{attribute}{incoming}: {}", ty.wgsl()));
            if matches!(ty, Ty::Resource(_) | Ty::Pointer(_)) {
                ctx.scope.insert(name, Value::new(incoming, ty));
                continue;
            }
            self.emit(&mut ctx, f, format!("{} = {incoming};", local.code));
            ctx.locals.insert(name.clone(), local.clone());
            ctx.scope.insert(name, local);
        }
        if mask_entry
            && let Some(annotation) = f.returns.as_deref()
            && self.value_annotation(annotation, &ctx)? != Ty::Scalar(Scalar::F32)
        {
            return Err(self.error(f, &ctx, "material_mask入口返回类型必须是f32"));
        }
        ctx.return_type = if surface_entry {
            Some(Ty::Surface)
        } else if mask_entry {
            Some(Ty::Scalar(Scalar::F32))
        } else if let Some(declaration) = &entry_declaration {
            declaration.result.as_ref().map(|r| r.ty.clone())
        } else {
            f.returns
                .as_deref()
                .map(|a| self.value_annotation(a, &ctx))
                .transpose()?
        };
        if entry_declaration
            .as_ref()
            .is_some_and(|d| d.stage == EntryStage::Compute)
            && ctx.return_type.as_ref().is_some_and(|t| *t != Ty::Void)
        {
            return Err(self.error(f, &ctx, "Compute入口只能返回None/void"));
        }
        self.stack.push(name.to_string());
        let flow = self.block(&f.body, &mut ctx)?;
        self.stack.pop();
        let inferred = ctx
            .returns
            .iter()
            .map(|(_, v)| v.ty.clone())
            .try_fold(
                Ty::Void,
                |a, b| {
                    if a == Ty::Void { Some(b) } else { join(&a, &b) }
                },
            )
            .ok_or_else(|| self.error(f, &ctx, "函数返回类型不一致"))?;
        let returned = ctx.return_type.clone().unwrap_or(inferred);
        if returned != Ty::Void && flow != Flow::Return {
            return Err(self.error(f, &ctx, "非void函数的所有执行路径必须返回值"));
        }
        if self.runtime_type(&returned) {
            return Err(self.error(f, &ctx, "函数不能按值返回runtime数组或unsized结构"));
        }
        if entry_declaration
            .as_ref()
            .is_some_and(|d| d.stage == EntryStage::Compute)
            && returned != Ty::Void
        {
            return Err(self.error(f, &ctx, "Compute入口不能返回值"));
        }
        if matches!(returned, Ty::Symbol(_) | Ty::Resource(_) | Ty::Pointer(_)) {
            return Err(self.error(f, &ctx, "资源名称不能作为运行时函数返回值"));
        }
        if returned.unnameable() {
            return Err(self.error(
                f,
                &ctx,
                "匿名内建结果不能用作WGSL helper返回类型；可在helper内生成并返回字段投影",
            ));
        }
        for (index, v) in &ctx.returns {
            let v = self.coerce(f, &ctx, v.clone(), &returned)?;
            ctx.lines[*index].text = if returned == Ty::Void {
                "return;".into()
            } else {
                format!("return {};", v.code)
            };
        }
        if self.mask_context {
            signature.push("mask_uv: vec2<f32>".into());
        } else if self.target == LoweringTarget::Surface {
            signature.push("input: XorSurfaceInput".into());
            signature.push("parameters: XorMaterialParameters".into());
        }
        let result = if returned == Ty::Void {
            String::new()
        } else {
            let attributes = entry_declaration
                .as_ref()
                .and_then(|d| d.result.as_ref())
                .map_or(String::new(), |r| r.attributes.wgsl());
            format!(" -> {attributes}{}", returned.wgsl())
        };
        let attribute = entry_declaration.map_or_else(String::new, |d| match d.stage {
            EntryStage::Compute => format!(
                "@compute @workgroup_size({}, {}, {}) ",
                d.workgroup_size[0], d.workgroup_size[1], d.workgroup_size[2]
            ),
            EntryStage::Vertex => "@vertex ".into(),
            EntryStage::Fragment => "@fragment ".into(),
        });
        self.output.push(Line {
            text: format!(
                "{attribute}fn {generated}({}){result} {{",
                signature.join(",")
            ),
            offset: f.start().to_usize(),
            standard: ctx.standard,
        });
        for local in ctx.locals.values() {
            if !matches!(local.ty, Ty::Symbol(_)) && !local.ty.unnameable() {
                self.output.push(Line {
                    text: format!("var {}: {};", local.code, local.ty.wgsl()),
                    offset: f.start().to_usize(),
                    standard: ctx.standard,
                })
            }
        }
        self.output.extend(ctx.lines);
        self.output.push(Line {
            text: "}".into(),
            offset: f.start().to_usize(),
            standard: ctx.standard,
        });
        self.instances
            .insert(key, (generated.clone(), returned.clone()));
        Ok((generated, returned))
    }
}
