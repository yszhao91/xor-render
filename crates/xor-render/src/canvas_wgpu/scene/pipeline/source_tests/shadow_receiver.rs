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
                    assert_eq!(
                        comparisons[0][1], result,
                        "不能把BRDF/贴图normal当作阴影接收平面"
                    );
                }
            }
        }
    }
}
