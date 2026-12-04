//! 实际纯Shader叶的Naga类型/控制流合同；独立f64黄金不调用生产helper。
#[path = "normal_moments/oracle.rs"]
mod oracle;

#[test]
fn normal_moment_shader_accepts_real_matrix_and_preserves_shared_abi_boundary() {
    let source = include_str!("../../shaders/normal_moments.wgsl");
    let module = wgpu::naga::front::wgsl::parse_str(source).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    let (_, function) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some("normal_moment_texture_variance"))
        .unwrap();
    assert_eq!(function.arguments.len(), 8);
    assert!(matches!(
        module.types[function.arguments[2].ty].inner,
        wgpu::naga::TypeInner::Matrix {
            columns: wgpu::naga::VectorSize::Tri,
            rows: wgpu::naga::VectorSize::Tri,
            ..
        }
    ));
    assert!(matches!(
        module.types[function.arguments[5].ty].inner,
        wgpu::naga::TypeInner::Scalar(wgpu::naga::Scalar {
            kind: wgpu::naga::ScalarKind::Uint,
            width: 4
        })
    ));
    // 该纯叶既不隐藏采样/导数，也不复制Scene/材质Uniform或产生GPU资源。
    assert!(module.global_variables.is_empty());
    assert!(module.entry_points.is_empty());
    for (_, helper) in module.functions.iter() {
        assert!(helper.expressions.iter().all(|(_, expression)| !matches!(
            expression,
            wgpu::naga::Expression::Derivative { .. } | wgpu::naga::Expression::ImageSample { .. }
        )));
    }
}
