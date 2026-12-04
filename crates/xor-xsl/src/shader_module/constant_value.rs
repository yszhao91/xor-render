//! 从既有specialization/effective.rs搬移的唯一标量投影；不解释运算。
use naga::{Expression, Literal, Module, TypeInner};

/// 只求值前端已生成的独立整数表达式，原作者模块仍由正常入口验证。
pub(crate) fn creation_array_length(expression: &str, f16: bool) -> Result<u32, String> {
    let directive = if f16 { "enable f16; " } else { "" };
    let source = format!("{directive}var<private> size_value: array<u32, {expression}>;");
    let capabilities = if f16 {
        naga::valid::Capabilities::SHADER_FLOAT16
    } else {
        naga::valid::Capabilities::empty()
    };
    let module = super::naga_core::parse(&source, capabilities)
        .map_err(|error| format!("固定数组长度求值失败：{}", error.message()))?;
    let array = module
        .global_variables
        .iter()
        .find_map(|(_, variable)| {
            (variable.name.as_deref() == Some("size_value")).then_some(variable)
        })
        .ok_or("固定数组长度探针缺少类型")?;
    match module.types[array.ty].inner {
        TypeInner::Array {
            size: naga::ArraySize::Constant(value),
            ..
        } => Ok(value.get()),
        _ => Err("固定数组长度必须求得正u32整数".into()),
    }
}

pub(crate) fn literal(
    module: &Module,
    mut handle: naga::Handle<Expression>,
) -> Result<Literal, String> {
    // 只沿Naga归约后的引用取值；Binary/Math/As仍由同Naga前端完成。
    for _ in 0..=module.global_expressions.len() {
        match module.global_expressions[handle] {
            Expression::Literal(value) => return Ok(value),
            Expression::Constant(c) => handle = module.constants[c].init,
            Expression::ZeroValue(ty) => {
                let TypeInner::Scalar(scalar) = module.types[ty].inner else {
                    return Err("Naga有效override零值不是标量".into());
                };
                return Literal::zero(scalar).ok_or_else(|| "Naga不能投影该标量零值".into());
            }
            _ => return Err("Naga特化override结果尚未成为已求值标量；不能猜测身份".into()),
        }
    }
    Err("Naga有效常量引用形成循环".into())
}
