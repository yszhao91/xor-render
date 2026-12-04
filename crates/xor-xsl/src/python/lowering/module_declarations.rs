//! 模块AnnAssign声明真实地址空间/override，不执行构造器或持GPU资源。
use super::*;
mod metadata;
impl Compiler<'_> {
    pub(super) fn module_declaration_kind(call: &ast::ExprCall) -> Option<&str> {
        let ast::Expr::Name(function) = call.func.as_ref() else {
            return None;
        };
        let kind = function.id.as_str();
        matches!(
            kind,
            "uniform" | "storage" | "workgroup" | "override" | "resource" | "private"
        )
        .then_some(kind)
    }

    pub(super) fn global_declaration(
        &mut self,
        target: &ast::Expr,
        expression: &ast::Expr,
        annotation: Option<&ast::Expr>,
        ctx: &Context,
    ) -> Result<bool> {
        let ast::Expr::Call(call) = expression else {
            return Ok(false);
        };
        let Some(kind) = Self::module_declaration_kind(call) else {
            return Ok(false);
        };
        if self.target != LoweringTarget::Module {
            return Err(self.error(
                call,
                ctx,
                "通用资源/override声明只能用于Module；Surface绑定仍归XMT",
            ));
        }
        let ast::Expr::Name(name) = target else {
            return Err(self.error(target, ctx, "模块资源必须赋给单个名称"));
        };
        let annotation = annotation.ok_or_else(|| {
            self.error(target, ctx, "模块资源/override必须以AnnAssign明确声明类型")
        })?;
        let ty = self.module_variable_annotation(annotation, ctx, kind == "workgroup")?;
        if self.globals.contains_key(name.id.as_str())
            || self.constants.contains_key(name.id.as_str())
            || self.functions.contains_key(name.id.as_str())
            || self.structures.contains_key(name.id.as_str())
        {
            return Err(self.error(target, ctx, "模块名称重复或与函数/结构冲突"));
        }
        if kind == "resource" {
            self.resource_declaration(target, call, annotation, ctx)?;
            return Ok(true);
        }
        if kind == "private" {
            self.private_declaration(target, call, ty, ctx)?;
            return Ok(true);
        }
        let metadata = self.declaration_keywords(call, ctx)?;
        if matches!(ty, Ty::Resource(_)) {
            return Err(self.error(annotation, ctx, "handle只能使用resource声明"));
        }
        let (text, writable) = match kind {
            "override" => {
                self.declaration_keys(call, ctx, &metadata, &["id"])?;
                if !matches!(ty, Ty::Scalar(_)) {
                    return Err(self.error(annotation, ctx, "override需要具体标量类型"));
                }
                let initializer = match call.args.as_slice() {
                    [] => String::new(),
                    [default] => self.override_initializer(default, ctx, &ty)?,
                    _ => return Err(self.error(call, ctx, "override至多接受一个标量默认值")),
                };
                let id = metadata
                    .get("id")
                    .map(|e| self.declaration_u32(e, ctx).map(|n| format!("@id({n}) ")))
                    .transpose()?
                    .unwrap_or_default();
                (
                    format!("{id}override {}: {}{initializer};", name.id, ty.wgsl()),
                    false,
                )
            }
            "workgroup" => {
                self.declaration_keys(call, ctx, &metadata, &[])?;
                if !call.args.is_empty() {
                    return Err(self.error(call, ctx, "workgroup声明不接受运行时初始值"));
                }
                (format!("var<workgroup> {}: {};", name.id, ty.wgsl()), true)
            }
            _ => {
                self.declaration_keys(
                    call,
                    ctx,
                    &metadata,
                    if kind == "storage" {
                        &["group", "binding", "access"]
                    } else {
                        &["group", "binding"]
                    },
                )?;
                if !call.args.is_empty() {
                    return Err(self.error(
                        call,
                        ctx,
                        "buffer声明使用group/binding命名实参，不接受运行时初始值",
                    ));
                }
                let group = self.declaration_u32(
                    self.required_declaration(call, ctx, &metadata, "group")?,
                    ctx,
                )?;
                let binding = self.declaration_u32(
                    self.required_declaration(call, ctx, &metadata, "binding")?,
                    ctx,
                )?;
                let (space, writable) = if kind == "storage" {
                    let access = self.declaration_string(
                        self.required_declaration(call, ctx, &metadata, "access")?,
                        ctx,
                    )?;
                    if !matches!(access, "read" | "read_write") {
                        return Err(self.error(call, ctx, "Storage access只能是read/read_write"));
                    }
                    (format!("storage, {access}"), access == "read_write")
                } else {
                    ("uniform".into(), false)
                };
                (
                    format!(
                        "@group({group}) @binding({binding}) var<{space}> {}: {};",
                        name.id,
                        ty.wgsl()
                    ),
                    writable,
                )
            }
        };
        self.global_lines.push(Line {
            text,
            offset: target.start().to_usize(),
            standard: false,
        });
        self.globals.insert(
            name.id.to_string(),
            Global {
                value: Value::new(name.id.to_string(), ty).with_stage(if kind == "override" {
                    ValueStage::Override
                } else {
                    ValueStage::Runtime
                }),
                reference: match kind {
                    "override" => None,
                    "uniform" => Some(Reference {
                        space: Space::Uniform,
                        access: Access::Read,
                    }),
                    "storage" => Some(Reference {
                        space: Space::Storage,
                        access: if writable {
                            Access::ReadWrite
                        } else {
                            Access::Read
                        },
                    }),
                    _ => Some(Reference {
                        space: Space::Workgroup,
                        access: Access::ReadWrite,
                    }),
                },
                override_value: kind == "override",
            },
        );
        Ok(true)
    }

    /// 默认值可引用先前的 override；所选阶段与显式覆盖决定何时求值。
    fn override_initializer(
        &mut self,
        default: &ast::Expr,
        ctx: &Context,
        ty: &Ty,
    ) -> Result<String> {
        let mut constant = Context {
            constant: true,
            creation_overrides: true,
            ..Default::default()
        };
        let mut value = self.expr(default, &mut constant)?;
        if value.stage == ValueStage::Runtime || !constant.lines.is_empty() {
            return Err(self.error(default, ctx, "override默认值必须为创建期表达式"));
        }
        if *ty == Ty::Scalar(Scalar::U32)
            && let Some(n) = value.integer
        {
            let n =
                u32::try_from(n).map_err(|_| self.error(default, ctx, "u32 override默认值越界"))?;
            value = Value::new(format!("{n}u"), ty.clone());
        }
        let value = self.coerce(default, ctx, value, ty)?;
        Ok(format!(" = {}", value.code))
    }
}
