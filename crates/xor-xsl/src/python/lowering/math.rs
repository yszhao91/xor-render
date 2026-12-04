//! 数学调用统一分派；前端只核类型和阶段，常量及运行期数值仍由同一Naga负责。
use super::*;
mod bit_ops;
mod derivatives;
mod existing;
mod float_ops;
mod packing;
mod select;
impl Compiler<'_> {
    pub(super) fn math(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        values: Vec<Value>,
    ) -> Result<Value> {
        let result = self
            .bit_math(call, ctx, name, &values)
            .or_else(|| self.derivative_math(call, ctx, name, &values))
            .or_else(|| self.float_math(call, ctx, name, &values))
            .or_else(|| self.packing_math(call, ctx, name, &values))
            .or_else(|| self.select_math(call, ctx, name, &values));
        if let Some(value) = result {
            return value;
        }
        if matches!(name, "modf" | "frexp") {
            return self.predeclared_math(call, ctx, name, &values);
        }
        self.existing_math(call, ctx, name, values)
    }
}
/// 参数已沿同一调用链按作者顺序求值；这里只形成原生内建调用，不重算实参。
fn native_value(name: &str, values: &[Value], ty: Ty) -> Value {
    Value::new(
        format!(
            "{name}({})",
            values
                .iter()
                .map(|v| v.code.as_str())
                .collect::<Vec<_>>()
                .join(",")
        ),
        ty,
    )
    .with_stage(Value::joined_stage(values))
}
pub(super) fn float_shape(ty: &Ty) -> Option<Scalar> {
    match ty {
        Ty::Scalar(s @ (Scalar::F32 | Scalar::F16))
        | Ty::Vector(s @ (Scalar::F32 | Scalar::F16), 2..=4) => Some(*s),
        _ => None,
    }
}
