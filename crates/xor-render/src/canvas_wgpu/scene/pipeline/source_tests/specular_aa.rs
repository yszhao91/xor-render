//! 真实Naga调用顺序与原Scene ABI；导数合法性由完整Validator证明。
use super::*;

#[test]
fn geometric_specular_derivatives_precede_material_discard_and_keep_scene_abi() {
    for storage in [false, true] {
        let source = shader_source_with_shadow_mode(storage, true, true);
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
        let calls: Vec<_> = fragment
            .body
            .iter()
            .filter_map(|statement| {
                let wgpu::naga::Statement::Call { function, .. } = statement else {
                    return None;
                };
                module.functions[*function].name.as_deref()
            })
            .collect();
        let at = |name| calls.iter().position(|call| *call == name).unwrap();
        assert!(at("geometric_specular_variance") < at("load_material"));
        assert!(at("load_material") < at("apply_alpha_mask"));
        assert!(at("apply_alpha_mask") < at("weather_deposition"));
        assert!(at("weather_deposition") < at("filtered_specular_roughness"));
        let (_, helper) = module
            .functions
            .iter()
            .find(|(_, f)| f.name.as_deref() == Some("geometric_specular_variance"))
            .unwrap();
        assert_eq!(
            helper
                .expressions
                .iter()
                .filter(|(_, expression)| matches!(
                    expression,
                    wgpu::naga::Expression::Derivative { .. }
                ))
                .count(),
            2
        );
        let (members, span) = structure(&module, "SceneParams");
        assert_eq!(
            u64::from(span),
            crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE
        );
        assert_eq!(
            members
                .iter()
                .find(|m| m.name.as_deref() == Some("viewport_origin"))
                .unwrap()
                .offset,
            416
        );
    }
}
