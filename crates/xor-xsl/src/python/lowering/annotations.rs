//! 注解读取固定类型。工作组数组另外允许由 Core 特化的创建期长度。
use super::*;
impl Compiler<'_> {
    pub(super) fn module_variable_annotation(
        &mut self,
        annotation: &ast::Expr,
        ctx: &Context,
        workgroup: bool,
    ) -> Result<Ty> {
        self.creation_annotation(annotation, ctx, workgroup)
    }

    /// 局部和函数签名的数组长度沿模块常量环境，运行时局部从不参与。
    pub(super) fn value_annotation(&mut self, annotation: &ast::Expr, ctx: &Context) -> Result<Ty> {
        self.creation_annotation(annotation, ctx, false)
    }

    fn creation_annotation(
        &mut self,
        annotation: &ast::Expr,
        ctx: &Context,
        workgroup: bool,
    ) -> Result<Ty> {
        if self.target != LoweringTarget::Module {
            return self.annotation(annotation, ctx);
        }
        let ast::Expr::Subscript(subscript) = annotation else {
            return self.annotation(annotation, ctx);
        };
        if !matches!(subscript.value.as_ref(), ast::Expr::Name(name) if name.id.as_str() == "array")
        {
            return self.annotation(annotation, ctx);
        }
        let ast::Expr::Tuple(tuple) = subscript.slice.as_ref() else {
            let element = self.value_annotation(&subscript.slice, ctx)?;
            return Ok(Ty::RuntimeArray(Box::new(element)));
        };
        let [element, count] = tuple.elts.as_slice() else {
            return self.annotation(annotation, ctx);
        };
        let element = self.value_annotation(element, ctx)?;
        if let ast::Expr::Constant(value) = count
            && let ast::Constant::Int(_) = value.value
        {
            let length = self.array_literal_count(value, ctx)?;
            return Ok(Ty::Array(Box::new(element), length));
        }
        let mut creation = Context {
            constant: true,
            creation_overrides: true,
            structure_constant_before: ctx.structure_constant_before,
            standard: ctx.standard,
            ..Default::default()
        };
        let value = self.expr(count, &mut creation)?;
        if !value.ty.integer() || value.stage == ValueStage::Runtime || !creation.lines.is_empty() {
            return Err(self.error(count, ctx, "数组长度须为i32或u32创建期表达式"));
        }
        if value.stage == ValueStage::Override {
            if !workgroup {
                return Err(self.error(count, ctx, "override数组只允许声明为最外层Workgroup内存"));
            }
            return Ok(Ty::WorkgroupArray(Box::new(element), value.code));
        }
        let length = self.fixed_array_length(count, ctx, value.code)?;
        Ok(Ty::Array(Box::new(element), length as usize))
    }

    fn array_literal_count(&self, count: &ast::ExprConstant, ctx: &Context) -> Result<usize> {
        let ast::Constant::Int(number) = &count.value else {
            return Err(self.error(count, ctx, "固定数组长度字面量须为整数"));
        };
        number
            .to_string()
            .parse::<usize>()
            .ok()
            .filter(|n| {
                *n > 0
                    && if self.target == LoweringTarget::Module {
                        u32::try_from(*n).is_ok()
                    } else {
                        *n <= 4096
                    }
            })
            .ok_or_else(|| {
                self.error(
                    count,
                    ctx,
                    "固定数组长度须为目标准入内的正u32整数（Surface上限4096）",
                )
            })
    }

    fn fixed_array_length(
        &mut self,
        count: &ast::Expr,
        ctx: &Context,
        expression: String,
    ) -> Result<u32> {
        if let Some(length) = self.array_lengths.get(&expression) {
            return Ok(*length);
        }
        self.array_length_source_bytes += expression.len();
        if self.array_length_source_bytes > crate::MAX_SOURCE_BYTES {
            return Err(self.error(count, ctx, "数组长度表达式累计超过64KiB源码预算"));
        }
        let length = crate::shader_module::creation_array_length(
            &expression,
            !self.directive_lines.is_empty(),
        )
        .map_err(|reason| self.error(count, ctx, reason))?;
        self.array_lengths.insert(expression, length);
        Ok(length)
    }

    pub(super) fn annotation(&self, e: &ast::Expr, ctx: &Context) -> Result<Ty> {
        if let Some(ty) = self.memory_annotation(e, ctx)? {
            return Ok(ty);
        }
        if let Some(ty) = self.resource_annotation(e, ctx)? {
            return Ok(ty);
        }
        if matches!(e,ast::Expr::Constant(c)if c.value==ast::Constant::None) {
            return Ok(Ty::Void);
        }
        if let ast::Expr::Subscript(s) = e
            && self.target == LoweringTarget::Module
            && matches!(s.value.as_ref(),ast::Expr::Name(n)if n.id.as_str()=="array")
            && !matches!(s.slice.as_ref(), ast::Expr::Tuple(_))
        {
            return Ok(Ty::RuntimeArray(Box::new(self.annotation(&s.slice, ctx)?)));
        }
        if let ast::Expr::Name(n) = e {
            let name = n.id.as_str();
            if name == "f16" || matches!(name, "vec2h" | "vec3h" | "vec4h") {
                if self.target != LoweringTarget::Module {
                    return Err(self.error(
                        e,
                        ctx,
                        "f16类型只属于显式通用Module，Surface ABI保持f32",
                    ));
                }
                return Ok(match name {
                    "f16" => Ty::Scalar(Scalar::F16),
                    "vec2h" => Ty::Vector(Scalar::F16, 2),
                    "vec3h" => Ty::Vector(Scalar::F16, 3),
                    _ => Ty::Vector(Scalar::F16, 4),
                });
            }
            let scalar = match name {
                "bool" => Some(Scalar::Bool),
                "int" | "i32" => Some(Scalar::I32),
                "u32" => Some(Scalar::U32),
                "float" | "f32" => Some(Scalar::F32),
                _ => None,
            };
            if let Some(s) = scalar {
                return Ok(Ty::Scalar(s));
            }
            for (prefix, s) in [
                ("vec", Scalar::F32),
                ("ivec", Scalar::I32),
                ("uvec", Scalar::U32),
                ("bvec", Scalar::Bool),
            ] {
                if let Some(width) = name
                    .strip_prefix(prefix)
                    .and_then(|v| v.parse::<usize>().ok())
                    .filter(|n| (2..=4).contains(n))
                {
                    return Ok(Ty::Vector(s, width));
                }
            }
            if let Some(shape) = name.strip_prefix("mat") {
                let dims = shape
                    .split('x')
                    .map(str::parse::<usize>)
                    .collect::<std::result::Result<Vec<_>, _>>();
                if let Ok(d) = dims {
                    let (c, r) = match d.as_slice() {
                        [n] => (*n, *n),
                        [c, r] => (*c, *r),
                        _ => (0, 0),
                    };
                    if (2..=4).contains(&c) && (2..=4).contains(&r) {
                        return Ok(Ty::Matrix(c, r));
                    }
                }
            }
            match name {
                "Surface" | "XorSurface" => return Ok(Ty::Surface),
                "SurfaceInput" | "XorSurfaceInput" => return Ok(Ty::Input),
                "MaterialParameters" | "XorMaterialParameters" => return Ok(Ty::Parameters),
                "TextureLoad" | "XorTextureLoad" => return Ok(Ty::TextureLoad),
                _ => (),
            }
            if let Some(s) = self.structures.get(name) {
                return Ok(Ty::Struct(s.name.clone()));
            }
        }
        if let ast::Expr::Subscript(s) = e
            && matches!(&*s.value,ast::Expr::Name(n) if n.id.as_str()=="array")
            && let ast::Expr::Tuple(t) = s.slice.as_ref()
            && let [element, count] = t.elts.as_slice()
            && let ast::Expr::Constant(c) = count
            && matches!(c.value, ast::Constant::Int(_))
        {
            let ty = self.annotation(element, ctx)?;
            let count = self.array_literal_count(c, ctx)?;
            return Ok(Ty::Array(Box::new(ty), count));
        }
        Err(self.error(e, ctx, "未知着色类型；数组使用array[类型,固定长度]"))
    }
}
