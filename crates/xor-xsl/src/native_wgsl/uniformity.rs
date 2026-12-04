//! Surface只提供宿主输入与语义导入规则；控制流/依赖传播由共同检查器唯一拥有。
mod input;
#[cfg(test)]
mod input_tests;
mod resources;
#[cfg(test)]
mod tests;

pub(super) use crate::shader_module::uniformity::Value;
use crate::shader_module::uniformity::{Policy, Result, validate_function};
use naga::{Function, Handle, Module};

struct SurfacePolicy;
impl Policy for SurfacePolicy {
    fn call_result(&self, function: &Function, arguments: &[Value]) -> Option<Value> {
        let name = function.name.as_deref()?;
        if let Some((_, operation)) = super::intrinsics::operation(name) {
            return Some(resources::result(operation, arguments));
        }
        super::parameter_imports::is_symbol(name).then(|| Value::scalar(true))
    }

    fn allow_global_store(&self) -> bool {
        false
    }

    fn non_uniform_message(&self) -> &'static str {
        "隐式导数/LOD位于非一致控制流；请在一致区域求梯度并显式Grad采样"
    }
}

/// Surface参数含实例索引；仅真实ABI首参数使用原逐字段输入资格，其余保持varying。
pub(super) fn validate(module: &Module, material: Handle<Function>) -> Result<()> {
    let arguments = module.functions[material]
        .arguments
        .iter()
        .enumerate()
        .map(|(index, argument)| {
            if index == 0 {
                input::surface_input(module, argument.ty)
            } else {
                Value::scalar(true)
            }
        })
        .collect();
    validate_function(module, material, arguments, &SurfacePolicy)
}
