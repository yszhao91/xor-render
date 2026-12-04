//! 固定32位整数的除法保Python向下取整，不通过浮点近似或冗余取模。
use super::*;
impl Compiler<'_> {
    pub(super) fn integer_division(
        &mut self,
        at: &impl Ranged,
        ctx: &mut Context,
        op: &ast::Operator,
        a: Value,
        b: Value,
        ty: Ty,
    ) -> Result<Value> {
        let stage = a.stage.max(b.stage);
        let pure = self.target == LoweringTarget::Module && stage != ValueStage::Runtime;
        let (left, right) = if pure {
            (a.code.clone(), b.code.clone())
        } else {
            let left = self.fresh();
            let right = self.fresh();
            self.emit(
                ctx,
                at,
                format!("let {left} = {}; let {right} = {};", a.code, b.code),
            );
            (left, right)
        };
        let code = if ty.scalar() == Some(Scalar::U32) {
            format!(
                "({left} {} {right})",
                if *op == ast::Operator::Mod { "%" } else { "/" }
            )
        } else {
            let remainder = if pure {
                format!("({left} % {right})")
            } else {
                let remainder = self.fresh();
                self.emit(ctx, at, format!("let {remainder} = {left} % {right};"));
                remainder
            };
            let zero = format!("{}(0)", ty.wgsl());
            let adjust =
                format!("({remainder} != {zero}) & (({remainder} < {zero}) != ({right} < {zero}))");
            if *op == ast::Operator::Mod {
                format!("({remainder} + select({zero}, {right}, {adjust}))")
            } else {
                format!(
                    "({left} / {right} - select({zero}, {}(1), {adjust}))",
                    ty.wgsl()
                )
            }
        };
        let mut result =
            Value::new(code, ty).with_stage(if pure { stage } else { ValueStage::Runtime });
        result.integer = self.static_integer(at, ctx, op, &a, &b)?;
        Ok(result)
    }
    pub(super) fn integer_power(
        &mut self,
        at: &impl Ranged,
        ctx: &mut Context,
        base: Value,
        exponent: Value,
    ) -> Result<Value> {
        if exponent.ty != Ty::Scalar(Scalar::U32) && exponent.integer.is_none() {
            return Err(self.error(
                at,
                ctx,
                "整数幂的动态指数使用u32；可能为负的指数请显式使用浮点pow",
            ));
        }
        let result = self.fresh();
        let factor = self.fresh();
        let power = self.fresh();
        self.emit(
            ctx,
            at,
            format!("var {result}: {} = {}(1);", base.ty.wgsl(), base.ty.wgsl()),
        );
        self.emit(
            ctx,
            at,
            format!(
                "var {factor} = {}; var {power} = u32({});",
                base.code, exponent.code
            ),
        );
        self.emit(ctx, at, format!("loop {{ if ({power} == 0u) {{ break; }} if (({power} & 1u) != 0u) {{ {result} *= {factor}; }}"));
        self.emit(
            ctx,
            at,
            format!("{power} >>= 1u; if ({power} != 0u) {{ {factor} *= {factor}; }} }}"),
        );
        let mut value = Value::new(result, base.ty.clone());
        value.integer = self.static_integer(at, ctx, &ast::Operator::Pow, &base, &exponent)?;
        Ok(value)
    }
    pub(super) fn static_integer(
        &self,
        at: &impl Ranged,
        ctx: &Context,
        op: &ast::Operator,
        a: &Value,
        b: &Value,
    ) -> Result<Option<i64>> {
        let (Some(a), Some(b)) = (a.integer, b.integer) else {
            return Ok(None);
        };
        let value = match op {
            ast::Operator::Add => a.checked_add(b),
            ast::Operator::Sub => a.checked_sub(b),
            ast::Operator::Mult => a.checked_mul(b),
            ast::Operator::Pow if b >= 0 => u32::try_from(b).ok().and_then(|b| a.checked_pow(b)),
            ast::Operator::FloorDiv if b != 0 => a
                .checked_div(b)
                .and_then(|q| q.checked_sub(i64::from(a % b != 0 && (a % b < 0) != (b < 0)))),
            ast::Operator::Mod if b != 0 => Some(if a % b != 0 && (a % b < 0) != (b < 0) {
                a % b + b
            } else {
                a % b
            }),
            ast::Operator::BitAnd => Some(a & b),
            ast::Operator::BitOr => Some(a | b),
            ast::Operator::BitXor => Some(a ^ b),
            ast::Operator::LShift if (0..32).contains(&b) => a.checked_shl(b as u32),
            ast::Operator::RShift if (0..32).contains(&b) => a.checked_shr(b as u32),
            _ => return Ok(None),
        };
        let value = value.ok_or_else(|| self.error(at, ctx, "静态整数运算溢出"))?;
        if i32::try_from(value).is_err() && u32::try_from(value).is_err() {
            return Err(self.error(at, ctx, "静态整数结果超出i32/u32范围"));
        }
        Ok(Some(value))
    }
}
