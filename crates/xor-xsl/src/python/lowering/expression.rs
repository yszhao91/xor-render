//! 真实表达式及位置，不把整数、布尔或数组压成浮点图节点。
use super::*;

pub(super) const EXPRESSION_CODE_LIMIT: usize = 16 * 1024;
impl Compiler<'_> {
    pub(super) fn expr(&mut self, e: &ast::Expr, ctx: &mut Context) -> Result<Value> {
        self.expr_with_freeze(e, ctx, true)
    }
    fn expr_with_freeze(
        &mut self,
        e: &ast::Expr,
        ctx: &mut Context,
        freeze: bool,
    ) -> Result<Value> {
        self.tick(e, ctx)?;
        if self.depth >= 64 {
            return Err(self.error(e, ctx, "表达式超过64层"));
        }
        self.depth += 1;
        let result = self.expression(e, ctx);
        self.depth -= 1;
        let mut value = result?;
        if !ctx.constant && matches!(value.ty, Ty::AbstractFloatVector(_)) {
            return Err(self.error(e, ctx, "抽象向量须在Module创建期具体化为同宽的f32/f16向量"));
        }
        if ctx.constant && (value.ty.abstract_float() || value.require_creation_validation) {
            ctx.require_creation_validation = true;
        }
        if matches!(value.ty, Ty::Atomic(_)) {
            return Err(self.error(
                e,
                ctx,
                "atomic内存不能普通读取，请使用atomic_load/address_of",
            ));
        }
        if value.code.len() > EXPRESSION_CODE_LIMIT {
            return Err(self.error(e, ctx, "单个表达式超过16KiB预算，请拆分有类型变量或函数"));
        }
        // Module新增真实内存副作用后，表达式值须在下一子表达式运行前读取。
        // 取址走reference_place；资源/原子/unsized/ptr保持引用，定义期与Surface字节不变。
        if freeze
            && self.target == LoweringTarget::Module
            && !ctx.constant
            && value.stage == ValueStage::Runtime
            && !matches!(e, ast::Expr::Constant(_))
            && value.integer.is_none()
            && self.copyable_type(&value.ty)
        {
            let name = self.fresh();
            self.emit(ctx, e, format!("let {name} = {};", value.code));
            value.code = name;
        }
        Ok(value)
    }
    fn expression(&mut self, e: &ast::Expr, ctx: &mut Context) -> Result<Value> {
        match e {
            ast::Expr::Constant(c) => match &c.value {
                ast::Constant::Str(s) => {
                    Ok(Value::new("", Ty::Symbol(s.clone())).with_stage(ValueStage::Const))
                }
                ast::Constant::Bool(b) => Ok(Value::new(b.to_string(), Ty::Scalar(Scalar::Bool))
                    .with_stage(ValueStage::Const)),
                ast::Constant::Int(n) => {
                    let n = n
                        .to_string()
                        .parse::<i64>()
                        .map_err(|_| self.error(e, ctx, "整数超出32位着色域"))?;
                    let (code, ty) = if i32::try_from(n).is_ok() {
                        (format!("{n}i"), Ty::Scalar(Scalar::I32))
                    } else if u32::try_from(n).is_ok() {
                        (format!("{n}u"), Ty::Scalar(Scalar::U32))
                    } else {
                        return Err(self.error(e, ctx, "整数超出i32/u32范围"));
                    };
                    let mut v = Value::new(code, ty).with_stage(ValueStage::Const);
                    v.integer = Some(n);
                    Ok(v)
                }
                ast::Constant::Float(v) => {
                    let value = *v as f32;
                    if !value.is_finite() {
                        return Err(self.error(e, ctx, "浮点常量必须是有限f32"));
                    }
                    Ok(Value::new(format!("{value:?}f"), Ty::Scalar(Scalar::F32))
                        .with_stage(ValueStage::Const))
                }
                _ => Err(self.error(e, ctx, "只接受静态字符串或GPU标量常量")),
            },
            ast::Expr::Name(n) => self.read_expression_name(n, ctx),
            ast::Expr::BinOp(b) => {
                let a = self.expr(&b.left, ctx)?;
                let c = self.expr(&b.right, ctx)?;
                self.binary(e, ctx, &b.op, a, c)
            }
            ast::Expr::UnaryOp(u) => {
                let v = self.expr(&u.operand, ctx)?;
                if u.op == ast::UnaryOp::USub && v.integer == Some(2147483648) {
                    let mut value = Value::new("(-2147483647i - 1i)", Ty::Scalar(Scalar::I32))
                        .with_stage(ValueStage::Const);
                    value.integer = Some(i64::from(i32::MIN));
                    return Ok(value);
                }
                let op = match u.op {
                    ast::UnaryOp::Not => {
                        self.boolean(e, ctx, &v)?;
                        "!"
                    }
                    ast::UnaryOp::UAdd if v.ty.numeric() || v.ty.abstract_float() => "",
                    ast::UnaryOp::USub if v.ty.abstract_float() => "-",
                    ast::UnaryOp::USub if v.ty.numeric() && v.ty.scalar() != Some(Scalar::U32) => {
                        "-"
                    }
                    ast::UnaryOp::Invert
                        if matches!(v.ty.scalar(), Some(Scalar::I32 | Scalar::U32)) =>
                    {
                        "~"
                    }
                    _ => return Err(self.error(e, ctx, "一元运算与着色类型不匹配")),
                };
                let mut result = Value::new(format!("({op}{})", v.code), v.ty).with_stage(v.stage);
                result.integer = v.integer.and_then(|i| {
                    if op == "-" {
                        i.checked_neg()
                    } else if op.is_empty() {
                        Some(i)
                    } else {
                        None
                    }
                });
                Ok(result)
            }
            ast::Expr::BoolOp(b) => self.short_circuit(b, ctx),
            ast::Expr::Compare(c) if c.ops.len() == 1 => {
                let a = self.expr(&c.left, ctx)?;
                let b = self.expr(&c.comparators[0], ctx)?;
                let ty =
                    join(&a.ty, &b.ty).ok_or_else(|| self.error(e, ctx, "比较操作数类型不兼容"))?;
                if ty.width() != 1 {
                    return Err(self.error(
                        e,
                        ctx,
                        "Python比较要求标量；向量请用all/any配合显式分量",
                    ));
                }
                let a = self.coerce(e, ctx, a, &ty)?;
                let b = self.coerce(e, ctx, b, &ty)?;
                let op = match c.ops[0] {
                    ast::CmpOp::Eq => "==",
                    ast::CmpOp::NotEq => "!=",
                    ast::CmpOp::Lt => "<",
                    ast::CmpOp::LtE => "<=",
                    ast::CmpOp::Gt => ">",
                    ast::CmpOp::GtE => ">=",
                    _ => return Err(self.error(e, ctx, "GPU不支持对象身份或容器成员比较")),
                };
                Ok(Value::new(
                    format!("({} {op} {})", a.code, b.code),
                    Ty::Scalar(Scalar::Bool),
                )
                .with_stage(a.stage.max(b.stage)))
            }
            ast::Expr::Call(c) => self.call(c, ctx),
            ast::Expr::Attribute(a) => {
                let v = self.expr_with_freeze(&a.value, ctx, false)?;
                self.attribute(e, ctx, v, a.attr.as_str())
            }
            ast::Expr::Subscript(s) => {
                // 投影先保基址，再求索引，最后读取选中值；不能先复制整块数组。
                let v = self.expr_with_freeze(&s.value, ctx, false)?;
                let i = self.expr(&s.slice, ctx)?;
                if !i.ty.integer() {
                    return Err(self.error(e, ctx, "数组/向量下标必须为整数"));
                }
                let (ty, length) = match &v.ty {
                    Ty::Array(t, n) => (*t.clone(), Some(*n)),
                    Ty::RuntimeArray(t) | Ty::WorkgroupArray(t, _) => (*t.clone(), None),
                    Ty::Vector(s, n) => (Ty::Scalar(*s), Some(*n)),
                    Ty::AbstractFloatVector(n) if i.stage == ValueStage::Const => {
                        (Ty::AbstractFloat, Some(*n))
                    }
                    Ty::Matrix(c, r) => (Ty::Vector(Scalar::F32, *r), Some(*c)),
                    _ => return Err(self.error(e, ctx, "此类型不能下标访问")),
                };
                if i.integer
                    .is_some_and(|n| n < 0 || length.is_some_and(|length| n as usize >= length))
                {
                    return Err(self.error(e, ctx, "静态下标越界"));
                }
                Ok(Value::new(format!("{}[{}]", v.code, i.code), ty)
                    .with_stage(v.stage.max(i.stage)))
            }
            ast::Expr::List(a) => self.array(e, ctx, &a.elts),
            ast::Expr::Tuple(a) => self.array(e, ctx, &a.elts),
            ast::Expr::IfExp(a) => self.conditional(a, ctx),
            _ => Err(self.error(e, ctx, "此Python表达式尚未纳入GPU语义")),
        }
    }
    pub(super) fn attribute(
        &self,
        e: &impl Ranged,
        ctx: &Context,
        v: Value,
        name: &str,
    ) -> Result<Value> {
        let (field, ty) = match &v.ty {
            Ty::Vector(..) | Ty::AbstractFloatVector(_) => {
                let family = if name.chars().all(|c| "xyzw".contains(c)) {
                    "xyzw"
                } else {
                    "rgba"
                };
                if name.is_empty()
                    || name.len() > 4
                    || name
                        .chars()
                        .any(|c| family.find(c).is_none_or(|i| i >= v.ty.width()))
                {
                    return Err(self.error(e, ctx, "无效或越界Swizzle"));
                }
                (
                    name.to_string(),
                    match (v.ty.scalar(), name.len()) {
                        (Some(s), 1) => Ty::Scalar(s),
                        (Some(s), n) => Ty::Vector(s, n),
                        (None, 1) => Ty::AbstractFloat,
                        (None, n) => Ty::AbstractFloatVector(n),
                    },
                )
            }
            Ty::Struct(n) => {
                let s = self.structures.values().find(|s| &s.name == n).unwrap();
                let (i, (_, ty)) = s
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.0 == name)
                    .ok_or_else(|| self.error(e, ctx, "结构字段不存在"))?;
                (format!("m{i}"), ty.clone())
            }
            Ty::BuiltinResult(result) => {
                let ty = result
                    .field(name)
                    .ok_or_else(|| self.error(e, ctx, "匿名内建结果字段不存在"))?;
                (name.into(), ty)
            }
            Ty::TextureLoad => {
                let ty = match name {
                    "value" => Ty::Vector(Scalar::F32, 4),
                    "valid" => Ty::Scalar(Scalar::Bool),
                    _ => return Err(self.error(e, ctx, "未知TextureLoad字段")),
                };
                (name.into(), ty)
            }
            Ty::Surface => {
                let ty = if name == "connected" {
                    Ty::Scalar(Scalar::U32)
                } else {
                    let field = crate::material_field(name)
                        .and_then(|field| field.surface)
                        .ok_or_else(|| self.error(e, ctx, "未知Surface字段"))?;
                    Self::field_type(field.location.value_type)
                };
                (name.into(), ty)
            }
            Ty::Input => {
                let ty = match name {
                    "uv0" | "uv1" | "uv0_dx" | "uv0_dy" | "uv1_dx" | "uv1_dy"
                    | "fragment_position" | "viewport_origin" | "viewport_size" => {
                        Ty::Vector(Scalar::F32, 2)
                    }
                    "world_position" | "world_position_dx" | "world_position_dy"
                    | "normal_world" | "camera_position" | "camera_forward" => {
                        Ty::Vector(Scalar::F32, 3)
                    }
                    "tangent_world" => Ty::Vector(Scalar::F32, 4),
                    "time_seconds" => Ty::Scalar(Scalar::F32),
                    "orthographic" => Ty::Scalar(Scalar::Bool),
                    _ => return Err(self.error(e, ctx, "未知SurfaceInput字段")),
                };
                (name.into(), ty)
            }
            Ty::Parameters => {
                let ty = if name == "named_parameters" {
                    Ty::Vector(Scalar::U32, 4)
                } else {
                    let field = crate::material_field(name)
                        .and_then(|field| field.parameter)
                        .ok_or_else(|| self.error(e, ctx, "未知MaterialParameters字段"))?;
                    Self::field_type(field.value_type)
                };
                (name.into(), ty)
            }
            _ => return Err(self.error(e, ctx, "此类型没有可读取的着色字段")),
        };
        Ok(Value::new(format!("{}.{}", v.code, field), ty).with_stage(v.stage))
    }
}
