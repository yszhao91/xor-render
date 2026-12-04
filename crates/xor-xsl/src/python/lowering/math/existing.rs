//! 已有数学入口保持旧转换与标准库优先级，新增严格重载由各职责叶负责。
use super::*;
impl Compiler<'_> {
    pub(super) fn existing_math(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        mut values: Vec<Value>,
    ) -> Result<Value> {
        let stage = Value::joined_stage(&values);
        let count = values.len();
        let half = values
            .iter()
            .any(|value| value.ty.scalar() == Some(Scalar::F16));
        let float = if half { Scalar::F16 } else { Scalar::F32 };
        let first = values
            .first()
            .ok_or_else(|| self.error(call, ctx, format!("未知函数或参数数量错误：{name}")))?
            .ty
            .clone();
        let (target, ret) = match name {
            "abs" | "sign" if count == 1 && first.numeric() => (first.clone(), first),
            "all" | "any" if count == 1 && matches!(first, Ty::Vector(Scalar::Bool, _)) => {
                (first, Ty::Scalar(Scalar::Bool))
            }
            "transpose" if count == 1 => {
                let Ty::Matrix(c, r) = first else {
                    return Err(self.error(call, ctx, "transpose需要矩阵"));
                };
                (Ty::Matrix(c, r), Ty::Matrix(r, c))
            }
            "determinant" if count == 1 => {
                if !matches!(first,Ty::Matrix(c,r) if c==r) {
                    return Err(self.error(call, ctx, "determinant需要方阵"));
                }
                (first, Ty::Scalar(Scalar::F32))
            }
            "dot" if count == 2 => {
                let t = join(&first, &values[1].ty)
                    .filter(|t| matches!(t, Ty::Vector(_, _)))
                    .ok_or_else(|| self.error(call, ctx, "dot需要同维度向量"))?;
                let s = t.scalar().unwrap();
                (t, Ty::Scalar(s))
            }
            "cross" if count == 2 => (Ty::Vector(float, 3), Ty::Vector(float, 3)),
            "length" if count == 1 => (first.with_scalar(float), Ty::Scalar(float)),
            "min" | "max" if count == 2 => {
                let t = join(&first, &values[1].ty)
                    .ok_or_else(|| self.error(call, ctx, "min/max类型不兼容"))?;
                (t.clone(), t)
            }
            "mix" | "clamp" if count == 3 => {
                let t = values
                    .iter()
                    .skip(1)
                    .try_fold(first.clone(), |a, v| join(&a, &v.ty))
                    .ok_or_else(|| self.error(call, ctx, "mix/clamp类型不兼容"))?;
                let t = if name == "mix" {
                    t.with_scalar(float)
                } else {
                    t
                };
                (t.clone(), t)
            }
            "pow" | "step" | "atan2" if count == 2 => {
                let t = join(&first, &values[1].ty)
                    .ok_or_else(|| self.error(call, ctx, "数学类型不兼容"))?
                    .with_scalar(float);
                (t.clone(), t)
            }
            "floor" | "ceil" | "round" | "trunc" | "fract" | "sin" | "cos" | "tan" | "asin"
            | "acos" | "atan" | "sqrt" | "inverseSqrt" | "exp" | "exp2" | "log" | "log2"
            | "normalize" | "degrees" | "radians"
                if count == 1 =>
            {
                let t = first.with_scalar(float);
                (t.clone(), t)
            }
            _ => return Err(self.error(call, ctx, format!("未知函数或参数数量错误：{name}"))),
        };
        if !target.numeric() && !matches!(target, Ty::Vector(Scalar::Bool, _)) {
            return Err(self.error(call, ctx, "内建数学需要数值类型"));
        }
        if half {
            // 半精度直接采用 WGSL 形状。仅 mix 的第三参数允许同底标量。
            for (index, value) in values.iter().enumerate() {
                if value.ty != target
                    && !(name == "mix" && index == 2 && value.ty == Ty::Scalar(Scalar::F16))
                {
                    return Err(self.error(call, ctx, format!("{name}的f16参数形状必须匹配")));
                }
            }
            return Ok(native_value(name, &values, ret));
        }
        for value in &mut values {
            *value = self.coerce(call, ctx, value.clone(), &target)?
        }
        Ok(native_value(name, &values, ret).with_stage(stage))
    }
}
