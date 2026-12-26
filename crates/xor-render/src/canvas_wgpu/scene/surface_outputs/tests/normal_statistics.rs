//! 实际Surface材质族保同frame、normal sampler与208Bflags；输出/Mask消费无第二套算法。
use super::*;

#[test]
fn normal_moment_surface_uses_same_effective_roughness_and_real_integer_flags() {
    let outputs = CanvasAuxiliaryOutputs {
        normal_roughness: true,
        ..Default::default()
    };
    for storage in [false, true] {
        let legacy = shader::source_for_temporal_layout(storage, true, true, outputs, false);
        assert_eq!(
            legacy,
            shader::source_for_statistics_layout(storage, true, true, outputs, false, false)
        );
        let source =
            shader::source_for_statistics_layout(storage, true, true, outputs, false, true);
        let module = parse(&source);
        let fragment = &module
            .entry_points
            .iter()
            .find(|e| e.name == "fs_surface")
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
        assert!(at("surface_normal_and_frame") < at("surface_texture_normal_variance"));
        assert!(at("surface_texture_normal_variance") < at("filtered_specular_roughness"));
        assert!(at("surface_texture_normal_variance") < at("apply_alpha_mask"));
        assert!(at("apply_alpha_mask") < at("weather_deposition"));
        assert!(at("weather_deposition") < at("filtered_specular_roughness"));
        assert_eq!(
            calls
                .iter()
                .filter(|name| **name == "filtered_specular_roughness")
                .count(),
            1
        );
        assert!(output(&module, "fs_surface", 0).is_some());
        for (name, binding) in [
            ("normal_mean_qxx_texture", 12),
            ("normal_qyy_cross_texture", 13),
        ] {
            let global = module
                .global_variables
                .iter()
                .find(|(_, global)| global.name.as_deref() == Some(name))
                .unwrap()
                .1;
            assert_eq!(
                global.binding,
                Some(wgpu::naga::ResourceBinding { group: 1, binding })
            );
        }
    }
}
