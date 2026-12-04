//! 算术提升遵守Python真除法，矩阵乘法及整数位运算保真实GPU类型。
use super::*;
impl Compiler<'_> {
    pub(super) fn binary(
        &mut self,
        e: &impl Ranged,
        ctx: &mut Context,
        op: &ast::Operator,
        mut a: Value,
        mut b: Value,
    ) -> Result<Value> {
        if a.ty.abstract_float() || b.ty.abstract_float() {
            return self.abstract_float_binary(e, ctx, op, a, b);
        }
        let stage = a.stage.max(b.stage);
        if matches!(
            op,
            ast::Operator::Div | ast::Operator::FloorDiv | ast::Operator::Mod
        ) && b.integer == Some(0)
        {
            return Err(self.error(e, ctx, "除数不能是静态零"));
        }
        if *op == ast::Operator::Pow
            && a.ty.integer()
            && b.ty.integer()
            && b.integer.is_none_or(|i| i >= 0)
        {
            return self.integer_power(e, ctx, a, b);
        }
        if matches!(op, ast::Operator::Mult | ast::Operator::MatMult) {
            let matrix = match (&a.ty, &b.ty) {
                (Ty::Matrix(ac, ar), Ty::Matrix(bc, br)) if ac == br => Some(Ty::Matrix(*bc, *ar)),
                (Ty::Matrix(c, r), Ty::Vector(Scalar::F32, n)) if c == n => {
                    Some(Ty::Vector(Scalar::F32, *r))
                }
                (Ty::Vector(Scalar::F32, n), Ty::Matrix(c, r)) if n == r => {
                    Some(Ty::Vector(Scalar::F32, *c))
                }
                (Ty::Matrix(..), Ty::Scalar(Scalar::F32)) => Some(a.ty.clone()),
                (Ty::Scalar(Scalar::F32), Ty::Matrix(..)) => Some(b.ty.clone()),
                _ => None,
            };
            if let Some(t) = matrix {
                return Ok(Value::new(format!("({} * {})", a.code, b.code), t).with_stage(stage));
            }
        }
        if matches!((&a.ty, &b.ty), (Ty::Matrix(..), Ty::Matrix(..)))
            && a.ty == b.ty
            && matches!(op, ast::Operator::Add | ast::Operator::Sub)
        {
            return Ok(Value::new(
                format!(
                    "({} {} {})",
                    a.code,
                    if *op == ast::Operator::Add { "+" } else { "-" },
                    b.code
                ),
                a.ty,
            )
            .with_stage(stage));
        }
        let mut ty = join(&a.ty, &b.ty)
            .filter(Ty::numeric)
            .ok_or_else(|| self.error(e, ctx, "算术操作数类型不兼容"))?;
        if ty.scalar() == Some(Scalar::F16) {
            if matches!(
                op,
                ast::Operator::Pow | ast::Operator::FloorDiv | ast::Operator::Mod
            ) {
                return Err(self.error(e, ctx, "本片f16仅支持加减乘除；幂/整除/取模仍未开放"));
            }
        } else if matches!(op, ast::Operator::Div | ast::Operator::Pow) {
            ty = ty.with_scalar(Scalar::F32)
        }
        let integer = matches!(ty.scalar(), Some(Scalar::I32 | Scalar::U32));
        if matches!(
            op,
            ast::Operator::BitAnd
                | ast::Operator::BitOr
                | ast::Operator::BitXor
                | ast::Operator::LShift
                | ast::Operator::RShift
        ) && !integer
        {
            return Err(self.error(e, ctx, "位运算需要整数类型"));
        }
        a = self.coerce(e, ctx, a, &ty)?;
        b = self.coerce(e, ctx, b, &ty)?;
        if integer && matches!(op, ast::Operator::FloorDiv | ast::Operator::Mod) {
            return self.integer_division(e, ctx, op, a, b, ty);
        }
        let code = match op {
            ast::Operator::Add => format!("({} + {})", a.code, b.code),
            ast::Operator::Sub => format!("({} - {})", a.code, b.code),
            ast::Operator::Mult => format!("({} * {})", a.code, b.code),
            ast::Operator::Div => format!("({} / {})", a.code, b.code),
            ast::Operator::Pow => format!("pow({}, {})", a.code, b.code),
            ast::Operator::Mod if !integer => {
                format!("({} - {} * floor({} / {}))", a.code, b.code, a.code, b.code)
            }
            ast::Operator::FloorDiv => format!("floor({} / {})", a.code, b.code),
            ast::Operator::BitAnd => format!("({} & {})", a.code, b.code),
            ast::Operator::BitOr => format!("({} | {})", a.code, b.code),
            ast::Operator::BitXor => format!("({} ^ {})", a.code, b.code),
            ast::Operator::LShift => format!(
                "({} << {}({}))",
                a.code,
                ty.with_scalar(Scalar::U32).wgsl(),
                b.code
            ),
            ast::Operator::RShift => format!(
                "({} >> {}({}))",
                a.code,
                ty.with_scalar(Scalar::U32).wgsl(),
                b.code
            ),
            _ => return Err(self.error(e, ctx, "此运算不适用当前着色类型")),
        };
        let mut result = Value::new(code, ty).with_stage(stage);
        result.integer = self.static_integer(e, ctx, op, &a, &b)?;
        Ok(result)
    }
}
