//! 完整生产族的阴影实参依赖：真实三角平面与BRDF着色法线保持分工。
use super::*;
use wgpu::naga::{Block, Expression, Function, Handle, Statement};

fn calls<'a>(block: &'a Block, result: &mut Vec<&'a Statement>) {
    for statement in block.iter() {
        match statement {
            Statement::Call { .. } => result.push(statement),
            Statement::Block(child) => calls(child, result),
            Statement::If { accept, reject, .. } => {
                calls(accept, result);
                calls(reject, result);
            }
            _ => {}
        }
    }
}

fn named(function: &Function, handle: Handle<Expression>, name: &str) {
    assert_eq!(
        function.named_expressions.get(&handle).map(String::as_str),
        Some(name)
    );
}

#[test]
fn shadow_receiver_all_quality_families_use_geometry_plane_before_shadow_compare() {
    use crate::production::SpecularAaMode;
    for quality in [
        SpecularAaMode::Disabled,
        SpecularAaMode::Geometric,
        SpecularAaMode::GeometricAndTexture,
        SpecularAaMode::TextureFootprint,
    ] {
        for storage in [false, true] {
            for full in [false, true] {
                for cascades in [false, true] {
                    let source =
                        shader_source_with_material_quality(storage, full, cascades, quality);
                    let module = wgpu::naga::front::wgsl::parse_str(&source).unwrap();
                    wgpu::naga::valid::Validator::new(
                        wgpu::naga::valid::ValidationFlags::all(),
                        wgpu::naga::valid::Capabilities::all(),
                    )
                    .validate(&module)
                    .unwrap();
                    let fragment = &module
                        .entry_points
                        .iter()
                        .find(|e| e.name == "fs_scene")
                        .unwrap()
                        .function;
                    let (receiver, helper) = module
                        .functions
                        .iter()
                        .find(|(_, f)| f.name.as_deref() == Some("shadow_receiver_normal"))
                        .unwrap();
                    assert!(helper.expressions.iter().all(|(_, e)| !matches!(
                        e,
                        Expression::ImageSample { .. } | Expression::Derivative { .. }
                    )));
                    let mut statements = Vec::new();
                    calls(&fragment.body, &mut statements);
                    let receiver_calls = statements
                        .iter()
                        .filter_map(|s| match s {
                            Statement::Call {
                                function,
                                arguments,
                                result,
                            } if *function == receiver => Some((arguments, result.unwrap())),
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(receiver_calls.len(), 1);
                    let (args, result) = receiver_calls[0];
                    named(fragment, args[0], "world_dx");
                    named(fragment, args[1], "world_dy");
                    let Expression::AccessIndex { base, index } = fragment.expressions[args[2]]
                    else {
                        panic!("接收朝向必须使用原几何法线");
                    };
                    assert!(matches!(
                        fragment.expressions[base],
                        Expression::FunctionArgument(0)
                    ));
                    let TypeInner::Struct { members, .. } =
                        &module.types[fragment.arguments[0].ty].inner
                    else {
                        panic!("顶点输出结构");
                    };
                    assert_eq!(members[index as usize].name.as_deref(), Some("normal"));
                    assert!(matches!(
                        fragment.expressions[args[4]],
                        Expression::FunctionArgument(1)
                    ));
                    let comparisons = statements
                        .iter()
                        .filter_map(|s| match s {
                            Statement::Call {
                                function,
                                arguments,
                                ..
                            } if module.functions[*function].name.as_deref()
                                == Some("shadow_visibility") =>
                            {
                                Some(arguments)
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(comparisons.len(), 1);
                    // 薄片会按入射面翻转几何法线，必须追到同一次几何计算，
                    // 并证明翻转函数只能返回原法线或其相反数。
                    let (thin, flip) = module
                        .functions
                        .iter()
                        .find(|(_, f)| f.name.as_deref() == Some("thin_shadow_normal"))
                        .unwrap();
                    let flipped = statements
                        .iter()
                        .filter_map(|s| match s {
                            Statement::Call {
                                function,
                                arguments,
                                result: Some(out),
                            } if *function == thin => Some((arguments, *out)),
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(flipped.len(), 1);
                    let (incoming, incident) = flipped[0];
                    assert_eq!(incoming[0], result, "翻面输入必须是几何接收平面");
                    assert_eq!(incoming[1], comparisons[0][2], "翻面与比较必须共用同一光向");
                    assert_eq!(comparisons[0][1], incident, "不能把贴图法线传给阴影比较");
                    let Some(Statement::Return { value: Some(ret) }) = flip.body.last() else {
                        panic!("薄片翻面必须返回几何法线");
                    };
                    let Expression::Select { accept, reject, .. } = flip.expressions[*ret] else {
                        panic!("薄片只能选择接收面朝向");
                    };
                    assert!(matches!(
                        flip.expressions[reject],
                        Expression::FunctionArgument(0)
                    ));
                    assert!(matches!(flip.expressions[accept], Expression::Unary {
                        op: wgpu::naga::UnaryOperator::Negate, expr
                    } if expr == reject));
                }
            }
        }
    }
}
