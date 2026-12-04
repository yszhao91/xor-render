//! 只描述WGSL整数builtin的异构参数类型；真实运算沿共同Naga/设备，不复制位算法。
use super::*;
impl Compiler<'_> {
    pub(super) fn bit_math(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        values: &[Value],
    ) -> Option<Result<Value>> {
        let arity = match name {
            "countLeadingZeros" | "countTrailingZeros" | "countOneBits" | "reverseBits"
            | "firstLeadingBit" | "firstTrailingBit" => 1,
            "extractBits" => 3,
            "insertBits" => 4,
            _ => return None,
        };
        Some((|| {
            if values.len() != arity {
                return Err(self.error(call, ctx, format!("位内建{name}需要{arity}个位置实参")));
            }
            let ty = &values[0].ty;
            if !matches!(
                ty,
                Ty::Scalar(Scalar::I32 | Scalar::U32)
                    | Ty::Vector(Scalar::I32 | Scalar::U32, 2..=4)
            ) {
                return Err(self.error(call, ctx, "位内建只接受i32/u32标量或vec2/3/4整数向量"));
            }
            let mut args = vec![values[0].code.clone()];
            let first_offset = if name == "insertBits" {
                if values[1].ty != *ty {
                    return Err(self.error(call, ctx, "insertBits的base与newbits必须严格同型"));
                }
                args.push(values[1].code.clone());
                2
            } else {
                1
            };
            for value in &values[first_offset..] {
                args.push(self.bit_offset(call, ctx, value)?);
            }
            if arity > 1 {
                let a = values[first_offset].integer;
                let b = values[first_offset + 1].integer;
                if let (Some(a), Some(b)) = (a, b)
                    && a.checked_add(b).is_none_or(|sum| sum > 32)
                {
                    return Err(self.error(call, ctx, "位区间offset+count定义期常量不能超过32"));
                }
            }
            Ok(
                Value::new(format!("{name}({})", args.join(",")), ty.clone())
                    .with_stage(Value::joined_stage(values)),
            )
        })())
    }
    fn bit_offset(&self, call: &ast::ExprCall, ctx: &Context, value: &Value) -> Result<String> {
        if value.ty == Ty::Scalar(Scalar::U32) {
            return Ok(value.code.clone());
        }
        // 前端已知的非负整数字面量/静态整数可按u32上下文定型，不隐转动态有符号值。
        if value.ty == Ty::Scalar(Scalar::I32)
            && let Some(n) = value.integer
            && let Ok(n) = u32::try_from(n)
        {
            return Ok(format!("{n}u"));
        }
        Err(self.error(call, ctx, "offset/count需要u32标量；动态i32须显式u32转换"))
    }
}
