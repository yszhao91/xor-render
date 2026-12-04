//! 精度变体保留真实Derivative效果；阶段及一致性仍交共同Naga/Module策略。
use super::*;
impl Compiler<'_> {
    pub(super) fn derivative_math(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        values: &[Value],
    ) -> Option<Result<Value>> {
        if !matches!(
            name,
            "dpdx"
                | "dpdy"
                | "fwidth"
                | "dpdxCoarse"
                | "dpdyCoarse"
                | "fwidthCoarse"
                | "dpdxFine"
                | "dpdyFine"
                | "fwidthFine"
        ) {
            return None;
        }
        Some((|| {
            if ctx.constant {
                return Err(self.error(call, ctx, "导数函数不能用于模块常量或默认值"));
            }
            if values.len() != 1 || float_shape(&values[0].ty) != Some(Scalar::F32) {
                return Err(self.error(call, ctx, "导数函数需要一个f32标量或浮点向量"));
            }
            Ok(native_value(name, values, values[0].ty.clone()).with_stage(ValueStage::Runtime))
        })())
    }
}
