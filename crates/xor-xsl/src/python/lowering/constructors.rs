//! 复合类型直接生成真实构造，不再拆成基向量图节点。
use super::*;
impl Compiler<'_> {
    pub(super) fn array(
        &mut self,
        e: &ast::Expr,
        ctx: &mut Context,
        elements: &[ast::Expr],
    ) -> Result<Value> {
        if elements.is_empty() || elements.len() > 4096 {
            return Err(self.error(e, ctx, "固定数组需1至4096元素"));
        }
        let values = elements
            .iter()
            .map(|v| self.expr(v, ctx))
            .collect::<Result<Vec<_>>>()?;
        let ty = values
            .iter()
            .skip(1)
            .try_fold(values[0].ty.clone(), |a, b| join(&a, &b.ty))
            .ok_or_else(|| self.error(e, ctx, "固定数组元素类型不一致"))?;
        let stage = Value::joined_stage(&values);
        let args = values
            .into_iter()
            .map(|v| self.coerce(e, ctx, v, &ty).map(|v| v.code))
            .collect::<Result<Vec<_>>>()?;
        let ty = Ty::Array(Box::new(ty), args.len());
        Ok(Value::new(
            format!(
                "{}({})",
                if ty.unnameable() {
                    "array".into()
                } else {
                    ty.wgsl()
                },
                args.join(",")
            ),
            ty,
        )
        .with_stage(stage))
    }
    pub(super) fn construct(
        &self,
        e: &impl Ranged,
        ctx: &Context,
        ty: Ty,
        values: Vec<Value>,
    ) -> Result<Value> {
        if ctx.structure_constant_before.is_some() && matches!(&ty, Ty::Struct(_)) {
            return Err(self.error(e, ctx, "结构数组长度暂不读取结构值构造依赖"));
        }
        if self.runtime_type(&ty) {
            return Err(self.error(e, ctx, "runtime数组不是可构造/复制的值类型"));
        }
        if !self.copyable_type(&ty) {
            return Err(self.error(
                e,
                ctx,
                "此类型不可按值构造，不能复制atomic/pointer/handle或unsized复合值",
            ));
        }
        let stage = Value::joined_stage(&values);
        let args = match &ty {
            Ty::Scalar(s)
                if values.len() == 1
                    && (values[0].ty.scalar().is_some() && values[0].ty.width() == 1
                        || matches!(s, Scalar::F32 | Scalar::F16)
                            && values[0].ty == Ty::AbstractFloat) =>
            {
                if *s == Scalar::Bool && values[0].ty != Ty::Scalar(Scalar::Bool) {
                    return Ok(Value::new(
                        format!("({} != {}(0))", values[0].code, values[0].ty.wgsl()),
                        ty,
                    )
                    .with_stage(stage));
                }
                values.into_iter().map(|v| v.code).collect::<Vec<_>>()
            }
            Ty::Vector(s, n) => {
                let width = values.iter().map(|v| v.ty.width()).sum::<usize>();
                if !(width == *n || values.len() == 1 && values[0].ty.width() == 1) {
                    return Err(self.error(e, ctx, "向量构造的分量数量不匹配"));
                }
                let mut args = Vec::new();
                let values_len = values.len();
                for v in values {
                    if matches!(
                        v.ty,
                        Ty::Matrix(..)
                            | Ty::Array(..)
                            | Ty::RuntimeArray(_)
                            | Ty::WorkgroupArray(..)
                            | Ty::Struct(_)
                            | Ty::Symbol(_)
                            | Ty::Resource(_)
                            | Ty::BuiltinResult(_)
                    ) {
                        return Err(self.error(e, ctx, "向量构造只接受标量或向量"));
                    }
                    if matches!(v.ty, Ty::AbstractFloatVector(_)) {
                        if !ty.materializes_abstract_vector(&v.ty) || values_len != 1 {
                            return Err(self.error(
                                e,
                                ctx,
                                "抽象向量只能具体化为同宽 f32/f16 向量",
                            ));
                        }
                        args.push(v.code);
                        continue;
                    }
                    let target = v.ty.with_scalar(*s);
                    args.push(if target == v.ty {
                        v.code
                    } else {
                        format!("{}({})", target.wgsl(), v.code)
                    });
                }
                args
            }
            Ty::Matrix(c, r) => {
                if values.len() == 1 && values[0].ty == Ty::Scalar(Scalar::F32) {
                    return Ok(Value::new(
                        format!(
                            "{}({})",
                            ty.wgsl(),
                            (0..*c)
                                .map(|column| format!(
                                    "vec{r}<f32>({})",
                                    (0..*r)
                                        .map(|row| if row == column {
                                            values[0].code.clone()
                                        } else {
                                            "0.0".into()
                                        })
                                        .collect::<Vec<_>>()
                                        .join(",")
                                ))
                                .collect::<Vec<_>>()
                                .join(",")
                        ),
                        ty,
                    )
                    .with_stage(stage));
                }
                if values.len() == *c && values.iter().all(|v| v.ty == Ty::Vector(Scalar::F32, *r))
                    || values.len() == c * r
                        && values.iter().all(|v| v.ty.numeric() && v.ty.width() == 1)
                {
                    values
                        .into_iter()
                        .map(|v| {
                            if v.ty == Ty::Scalar(Scalar::I32) || v.ty == Ty::Scalar(Scalar::U32) {
                                format!("f32({})", v.code)
                            } else {
                                v.code
                            }
                        })
                        .collect()
                } else {
                    return Err(self.error(e, ctx, "矩阵构造需要对角标量、列向量或全部f32分量"));
                }
            }
            Ty::Struct(n) => {
                let s = self.structures.values().find(|s| &s.name == n).unwrap();
                if s.fields.len() != values.len() {
                    return Err(self.error(e, ctx, "结构构造参数数量不匹配"));
                }
                values
                    .into_iter()
                    .zip(&s.fields)
                    .map(|(v, (_, t))| self.coerce(e, ctx, v, t).map(|v| v.code))
                    .collect::<Result<Vec<_>>>()?
            }
            _ => return Err(self.error(e, ctx, "不支持此类型构造或参数数量")),
        };
        Ok(Value::new(format!("{}({})", ty.wgsl(), args.join(",")), ty).with_stage(stage))
    }
}
