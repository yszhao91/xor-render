//! 同一模块符号/结构/常量收集；不执行Python。
use super::*;
impl<'a> Compiler<'a> {
    pub(super) fn collect_module(&mut self, suite: &'a [ast::Stmt]) -> Result<()> {
        for s in super::super::super::standard::library()? {
            if let ast::Stmt::FunctionDef(f) = s {
                self.functions.insert(
                    f.name.to_string(),
                    Definition {
                        ast: f.clone(),
                        standard: true,
                    },
                );
            }
        }
        self.collect_directives(suite)?;
        let mut user_names = BTreeSet::new();
        let mut module_names = BTreeSet::new();
        for s in suite {
            match s {
                ast::Stmt::FunctionDef(f) => {
                    if self.target == LoweringTarget::Module && f.name.as_str() == "enable" {
                        return Err(self.error(
                            f,
                            &Context::default(),
                            "enable是Module扩展声明保留名",
                        ));
                    }
                    if f.name.as_str() == "parameter" {
                        return Err(self.error(
                            f,
                            &Context::default(),
                            "parameter是模块参数声明保留入口",
                        ));
                    }
                    if !user_names.insert(f.name.to_string()) {
                        return Err(self.error(f, &Context::default(), "函数名称重复"));
                    }
                    self.functions.insert(
                        f.name.to_string(),
                        Definition {
                            ast: f.clone(),
                            standard: false,
                        },
                    );
                }
                ast::Stmt::ClassDef(c) => {
                    if !c.bases.is_empty() || !c.keywords.is_empty() || !c.decorator_list.is_empty()
                    {
                        return Err(self.error(
                            c,
                            &Context::default(),
                            "着色结构声明不接受继承、元类或装饰器",
                        ));
                    }
                    if self.structures.contains_key(c.name.as_str()) {
                        return Err(self.error(c, &Context::default(), "结构名称重复"));
                    }
                    let name = if self.target == LoweringTarget::Module {
                        c.name.to_string()
                    } else {
                        format!("XsStruct{}", self.structures.len())
                    };
                    self.structures.insert(
                        c.name.to_string(),
                        Structure {
                            name,
                            fields: Vec::new(),
                            offset: c.start().to_usize(),
                            field_offsets: Vec::new(),
                            field_attributes: Vec::new(),
                            runtime_array: false,
                            copyable: true,
                        },
                    );
                }
                ast::Stmt::ImportFrom(i)
                    if i.module.as_ref().is_some_and(|m| m.as_str() == "xsl") =>
                {
                    if i.level.is_some_and(|x| x.to_u32() != 0)
                        || i.names
                            .iter()
                            .any(|n| n.asname.is_some() || n.name.as_str() == "*")
                    {
                        return Err(self.error(
                            i,
                            &Context::default(),
                            "XSL导入仅为无别名的命名声明",
                        ));
                    }
                }
                ast::Stmt::Assign(a) => {
                    if let [ast::Expr::Name(name)] = a.targets.as_slice() {
                        module_names.insert(name.id.as_str());
                    }
                }
                ast::Stmt::AnnAssign(a) => {
                    if let ast::Expr::Name(name) = a.target.as_ref() {
                        module_names.insert(name.id.as_str());
                    }
                }
                ast::Stmt::Assert(_) if self.target == LoweringTarget::Module => (),
                _ if Self::is_enable(s) => (),
                ast::Stmt::Expr(e) if matches!(&*e.value,ast::Expr::Constant(c) if matches!(c.value,ast::Constant::Str(_))) =>
                    {}
                _ => {
                    return Err(self.error(
                        s,
                        &Context::default(),
                        "模块只允许声明函数、结构、常量与xsl命名导入",
                    ));
                }
            }
        }
        if self.target == LoweringTarget::Module && !self.structures.is_empty() {
            self.structure_constants = StructureConstants::index(suite);
        }
        for s in suite {
            if let ast::Stmt::ClassDef(c) = s {
                let field_context = Context {
                    structure_constant_before: (self.target == LoweringTarget::Module)
                        .then(|| c.start().to_usize()),
                    ..Default::default()
                };
                let mut fields = Vec::new();
                let mut offsets = Vec::new();
                let mut attributes = Vec::new();
                for field in &c.body {
                    match field {
                        ast::Stmt::AnnAssign(a) if a.value.is_none() => {
                            let ast::Expr::Name(n) = a.target.as_ref() else {
                                return Err(self.error(
                                    a,
                                    &Context::default(),
                                    "结构字段须为命名类型声明",
                                ));
                            };
                            if fields.iter().any(|(name, _)| name == n.id.as_str()) {
                                return Err(self.error(a, &Context::default(), "结构字段重复"));
                            }
                            let io = self.io_annotation(&a.annotation, &field_context)?;
                            attributes.push(io.attributes);
                            let ty = io.ty;
                            fields.push((n.id.to_string(), ty));
                            offsets.push(field.start().to_usize());
                        }
                        ast::Stmt::Pass(_) => (),
                        _ => {
                            return Err(self.error(
                                field,
                                &Context::default(),
                                "结构体只包含无默认值的类型字段",
                            ));
                        }
                    }
                }
                if fields.is_empty() || fields.len() > 64 {
                    return Err(self.error(c, &Context::default(), "结构须包含1至64字段"));
                }
                let structure = self.structures.get_mut(c.name.as_str()).unwrap();
                structure.fields = fields;
                structure.field_offsets = offsets;
                structure.field_attributes = attributes;
            }
        }
        self.check_structures()?;
        // 只转移声明位置对应的缓存值。普通常量表仍按原声明顺序写入。
        let mut field_constants = std::mem::take(&mut self.structure_constants).into_values();
        let mut globals = Context {
            constant: true,
            ..Default::default()
        };
        for s in suite {
            let (target, value, annotation) = match s {
                ast::Stmt::Assert(assertion) => {
                    self.lower_const_assert(assertion, &mut globals)?;
                    continue;
                }
                ast::Stmt::Assign(a) => {
                    if a.targets.len() != 1 {
                        return Err(self.error(a, &globals, "模块常量或参数声明须赋给单个变量"));
                    }
                    (&a.targets[0], a.value.as_ref(), None)
                }
                ast::Stmt::AnnAssign(a) if a.value.is_some() => (
                    a.target.as_ref(),
                    a.value.as_deref().unwrap(),
                    Some(a.annotation.as_ref()),
                ),
                ast::Stmt::AnnAssign(a) => {
                    return Err(self.error(a, &globals, "模块声明需要具体常量或parameter默认值"));
                }
                _ => continue,
            };
            let ast::Expr::Name(name) = target else {
                return Err(self.error(s, &globals, "模块常量须使用简单名称"));
            };
            if self.global_declaration(target, value, annotation, &globals)? {
                continue;
            }
            if self.target == LoweringTarget::Module
                && matches!(value,ast::Expr::Call(c) if matches!(c.func.as_ref(),ast::Expr::Name(n)if n.id.as_str()=="parameter"))
            {
                return Err(self.error(
                    value,
                    &globals,
                    "parameter属于Surface参数接口；通用Module使用真实资源/override声明",
                ));
            }
            if self.parameter_declaration(target, value, annotation, &globals)? {
                continue;
            }
            if self.parameters.contains_key(name.id.as_str())
                || self.globals.contains_key(name.id.as_str())
            {
                return Err(self.error(target, &globals, "参数引用与模块常量名称重复"));
            }
            if matches!(
                name.id.as_str(),
                "PARAMETERS" | "TEXTURES" | "RESOURCES" | "BINDINGS"
            ) || matches!(value, ast::Expr::Dict(_))
            {
                return Err(self.error(
                    s,
                    &globals,
                    "材质参数与资源绑定归.xmt；XSL模块只声明着色常量、类型和函数",
                ));
            }
            let mut v = match field_constants.remove(&s.start().to_usize()) {
                Some(value) => value,
                None => self.lower_module_constant(value, annotation, &mut globals)?,
            };
            if !globals.lines.is_empty() {
                return Err(self.error(s, &globals, "模块常量不能包含运行时语句"));
            }
            if v.require_creation_validation {
                // 保留未使用的声明，使 Naga 同样验证其创建期值和诊断。
                let mut generated = self.fresh();
                while module_names.contains(generated.as_str()) {
                    generated = self.fresh();
                }
                self.global_lines.push(Line {
                    text: format!("const {generated} = {};", v.code),
                    offset: value.start().to_usize(),
                    standard: false,
                });
                v.code = generated;
            }
            if self
                .constants
                .insert(name.id.to_string(), v.clone())
                .is_some()
            {
                return Err(self.error(s, &globals, "模块常量重复"));
            }
            globals.scope.insert(name.id.to_string(), v);
        }
        if self.target == LoweringTarget::Module {
            self.collect_function_assertions(suite)?;
            self.collect_entries()?;
        }
        Ok(())
    }
}
