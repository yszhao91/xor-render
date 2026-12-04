//! material可达闭包一次分析真实输入来源；未调用函数或同型伪输入不制造动态需求。
use super::control_flow;
use naga::{Expression as E, Handle};
use std::collections::BTreeMap;
mod origin;
type Function = Handle<naga::Function>;
type Expr = Handle<naga::Expression>;
type Path = Vec<Option<u32>>;

#[derive(Default)]
struct Facts {
    stores: Vec<(Expr, Expr)>,
    returns: Vec<Expr>,
    calls: Vec<Call>,
}
struct Call {
    function: Function,
    arguments: Vec<Expr>,
    result: Option<Expr>,
}

#[derive(Default)]
pub(super) struct InputUsage {
    pub uses_uv1: bool,
    pub uses_time_seconds: bool,
}

pub(super) fn usage(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    material: Function,
) -> InputUsage {
    let mut facts = BTreeMap::new();
    let mut pending = vec![material];
    while let Some(function) = pending.pop() {
        if facts.contains_key(&function) {
            continue;
        }
        let mut fact = Facts::default();
        control_flow::visit(
            &module.functions[function].body,
            |statement| match statement {
                naga::Statement::Store { pointer, value } => fact.stores.push((*pointer, *value)),
                naga::Statement::Return { value: Some(value) } => fact.returns.push(*value),
                naga::Statement::Call {
                    function,
                    arguments,
                    result,
                } => {
                    pending.push(*function);
                    fact.calls.push(Call {
                        function: *function,
                        arguments: arguments.clone(),
                        result: *result,
                    });
                }
                _ => (),
            },
        );
        facts.insert(function, fact);
    }
    let input = module.functions[material].arguments[0].ty;
    let origins = origin::Origins::new(module, material, &facts);
    let mut usage = InputUsage::default();
    for function in facts.keys() {
        for (_, expression) in module.functions[*function].expressions.iter() {
            let E::AccessIndex { base, index } = expression else {
                continue;
            };
            if !matches!(*index, 1 | 4 | 5 | 11) {
                continue;
            }
            let ty = &info[*function][*base].ty;
            let input_type = matches!(ty, naga::proc::TypeResolution::Handle(handle) if *handle == input)
                || matches!(ty.inner_with(&module.types),
                        naga::TypeInner::Pointer { base, .. } if *base == input);
            if input_type && origins.is_input(*function, *base) {
                if *index == 11 {
                    usage.uses_time_seconds = true;
                } else {
                    usage.uses_uv1 = true;
                }
            }
        }
    }
    usage
}
