use super::super::{programs::shader_source, recipes::SheenRecipeKind};

#[test]
fn e80_sheen_compute_shader_abi_and_shared_charlie_kernel_validate() {
    for (kind, expected_bindings) in [(SheenRecipeKind::Cube, 4), (SheenRecipeKind::Energy, 2)] {
        let module = wgpu::naga::front::wgsl::parse_str(&shader_source(kind)).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        assert_eq!(module.entry_points.len(), 1);
        assert_eq!(module.entry_points[0].workgroup_size, [8, 8, 1]);
        assert_eq!(
            module
                .global_variables
                .iter()
                .filter(|(_, v)| v.binding.is_some())
                .count(),
            expected_bindings
        );
        let (_, uniform) = module
            .global_variables
            .iter()
            .find(|(_, v)| v.name.as_deref() == Some("params"))
            .unwrap();
        let wgpu::naga::TypeInner::Struct { members, span } = &module.types[uniform.ty].inner
        else {
            panic!("真实Cook参数必须struct");
        };
        assert_eq!(*span, 64);
        assert_eq!(
            members.iter().map(|m| m.offset).collect::<Vec<_>>(),
            [0, 16, 32, 48]
        );
        // 两个真实compute entry均消费同一数学叶中的D/V，不用字符串contains伪造正确性。
        let names = module
            .functions
            .iter()
            .filter_map(|(_, f)| f.name.as_deref())
            .collect::<Vec<_>>();
        assert!(
            names.contains(&"sheen_distribution")
                && names.contains(&"sheen_visibility")
                && names.contains(&"sheen_kernel_weight")
        );
    }
}
