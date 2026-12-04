//! CPU只核真实匿名IR/引用/Span；数值与真实PBR能力不能由这些断言代替。
use super::*;
use naga::{BinaryOperator, Expression, PredeclaredType, Scalar, TypeInner, VectorSize};

#[test]
fn anonymous_mutable_results_keep_special_type_local_array_copy_and_no_bridge() {
    let module = linked_probe(AUTHOR, HOST, Default::default()).unwrap();
    let special = &module.special_types.predeclared_types;
    let modf = special[&PredeclaredType::ModfResult {
        size: Some(VectorSize::Bi),
        scalar: Scalar::F32,
    }];
    let frexp = special[&PredeclaredType::FrexpResult {
        size: None,
        scalar: Scalar::F32,
    }];
    assert!(
        module
            .types
            .iter()
            .any(|(_, ty)| matches!(ty.inner,TypeInner::Array{base,..}if base==modf))
    );
    let (handle, function) = module
        .functions
        .iter()
        .find(|(_, function)| {
            function
                .local_variables
                .iter()
                .any(|(_, local)| local.name.as_deref() == Some("parts"))
        })
        .unwrap();
    assert!(function.local_variables.len() >= 4);
    assert!(
        function
            .local_variables
            .iter()
            .any(|(_, local)| local.ty == frexp)
    );
    let fragment = module
        .entry_points
        .iter()
        .find(|entry| entry.stage == naga::ShaderStage::Fragment)
        .unwrap();
    assert!(
        fragment
            .function
            .expressions
            .iter()
            .any(|(_, expression)| matches!(expression,
        Expression::CallResult(target) if *target==handle))
    );
    assert!(
        !module
            .functions
            .iter()
            .any(|(_, function)| function.name.as_deref() == Some(BRIDGE))
    );
    let mut stores = 0;
    crate::shader_module::control_flow::visit(&function.body, |statement| {
        stores += usize::from(matches!(statement, naga::Statement::Store { .. }));
    });
    assert!(
        stores >= 3,
        "真实局部字段写入不能被伪命名结构或占位初始化替代"
    );
}

#[test]
fn colliding_helpers_are_isolated_by_ir_handle_not_source_text() {
    let author = r#"fn collision(x:f32)->f32{return x+2.0;}
        fn authored_value(x:f32)->vec4<f32>{return vec4<f32>(collision(x));}"#;
    let host = r#"fn collision(x:f32)->f32{return x*3.0;}
        fn author_bridge(x:f32)->vec4<f32>{return vec4<f32>(0.0);}
        @fragment fn fs(@builtin(position)p:vec4<f32>)->@location(0) vec4<f32>{return author_bridge(collision(p.x));}"#;
    let module = linked_probe(author, host, Default::default()).unwrap();
    let (host_handle, host_function) = module
        .functions
        .iter()
        .find(|(_, function)| function.name.as_deref() == Some("collision"))
        .unwrap();
    assert!(
        host_function
            .expressions
            .iter()
            .any(|(_, expression)| matches!(
                expression,
                Expression::Binary {
                    op: BinaryOperator::Multiply,
                    ..
                }
            ))
    );
    let (author_handle, _) = module
        .functions
        .iter()
        .find(|(_, function)| {
            function.expressions.iter().any(|(_, expression)| {
                matches!(
                    expression,
                    Expression::Binary {
                        op: BinaryOperator::Add,
                        ..
                    }
                )
            })
        })
        .unwrap();
    assert_ne!(host_handle, author_handle);
    assert_ne!(
        module.functions[author_handle].name.as_deref(),
        Some("collision")
    );
}

#[test]
fn remapped_spans_keep_author_and_host_utf8_byte_ranges_separate() {
    let module = linked_probe(AUTHOR, HOST, Default::default()).unwrap();
    let author = module
        .functions
        .iter()
        .find(|(_, function)| {
            function
                .local_variables
                .iter()
                .any(|(_, local)| local.name.as_deref() == Some("parts"))
        })
        .unwrap()
        .0;
    let span = module.functions.get_span(author).to_range().unwrap();
    assert!(span.start < AUTHOR.len() && span.end <= AUTHOR.len());
    let fragment = module
        .entry_points
        .iter()
        .find(|entry| entry.stage == naga::ShaderStage::Fragment)
        .unwrap();
    let argument = fragment
        .function
        .expressions
        .iter()
        .find(|(_, expression)| matches!(expression, Expression::FunctionArgument(0)))
        .unwrap()
        .0;
    let span = fragment
        .function
        .expressions
        .get_span(argument)
        .to_range()
        .unwrap();
    let offset = AUTHOR.len() + 1;
    assert!(span.start >= offset && span.end <= offset + HOST.len());
    assert_eq!(&HOST[span.start - offset..span.end - offset], "position");
}
