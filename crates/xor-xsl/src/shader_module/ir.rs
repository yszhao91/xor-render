//! 统一实际IR形状计数，包含入口函数体；不将节点数解释成执行次数或RSS。
pub(crate) fn ir_items(module: &naga::Module) -> usize {
    module.types.len()
        + module.constants.len()
        + module.overrides.len()
        + module.global_variables.len()
        + module.global_expressions.len()
        + module
            .functions
            .iter()
            .map(|(_, f)| function_items(f))
            .sum::<usize>()
        + module
            .entry_points
            .iter()
            .map(|e| 1 + function_items(&e.function))
            .sum::<usize>()
}

fn function_items(function: &naga::Function) -> usize {
    function.expressions.len() + function.local_variables.len() + body_stats(&function.body).0
}

pub(crate) fn body_stats(body: &naga::Block) -> (usize, bool) {
    let mut count = 0;
    let mut loops = false;
    super::control_flow::visit(body, |statement| {
        count += 1;
        loops |= matches!(statement, naga::Statement::Loop { .. });
    });
    (count, loops)
}
