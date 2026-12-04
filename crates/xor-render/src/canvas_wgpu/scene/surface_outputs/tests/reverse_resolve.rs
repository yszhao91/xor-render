//! 核真实生成WGSL的Naga IR，不以另写CPU选样器充当生产算法证明。
use wgpu::naga::{BinaryOperator, Expression, Literal, Module};

pub(super) fn assert_reverse_resolve(module: &Module) {
    let function = &module
        .entry_points
        .iter()
        .find(|entry| entry.name == "fs_resolve")
        .unwrap()
        .function;
    let (nearest, variable) = function
        .local_variables
        .iter()
        .find(|(_, variable)| variable.name.as_deref() == Some("nearest"))
        .unwrap();
    assert!(matches!(
        function.expressions[variable.init.unwrap()],
        Expression::Literal(Literal::F32(0.0))
    ));
    let comparisons: Vec<_> = function
        .expressions
        .iter()
        .filter_map(|(_, expression)| {
            let Expression::Binary { op, right, .. } = expression else {
                return None;
            };
            let Expression::Load { pointer } = &function.expressions[*right] else {
                return None;
            };
            matches!(&function.expressions[*pointer], Expression::LocalVariable(value) if *value == nearest)
                .then_some(*op)
        })
        .collect();
    // strict >才会取最近反向深度且不以相等样本覆盖先到的最低序号。
    assert_eq!(comparisons, [BinaryOperator::Greater]);
    let selected = function
        .local_variables
        .iter()
        .find(|(_, variable)| variable.name.as_deref() == Some("selected"))
        .unwrap()
        .1;
    assert!(matches!(
        function.expressions[selected.init.unwrap()],
        Expression::Literal(Literal::I32(0))
    ));
    let found = function
        .local_variables
        .iter()
        .find(|(_, variable)| variable.name.as_deref() == Some("found"))
        .unwrap()
        .1;
    assert!(matches!(
        function.expressions[found.init.unwrap()],
        Expression::Literal(Literal::Bool(false))
    ));
}
