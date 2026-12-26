//! 完整实际Shader材质族的整数ABI与调用路径，纯布局验证不冒称GPU消费者完成。
use super::*;

fn parse(source: &str) -> wgpu::naga::Module {
    let module = wgpu::naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    module
}

pub(super) fn fragment_contract(module: &wgpu::naga::Module, entry: &str) {
    let fragment = &module
        .entry_points
        .iter()
        .find(|e| e.name == entry)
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
    // 只一次effective roughness过滤；主Direct/IBL/Surface不能再各自二次扩核。
    assert_eq!(
        calls
            .iter()
            .filter(|name| **name == "filtered_specular_roughness")
            .count(),
        1
    );
}

#[test]
fn production_normal_moment_flavor_has_real_sampling_and_preserves_legacy_shader_abi() {
    for storage in [false, true] {
        for full in [false, true] {
            let legacy = shader_source_with_shadow_mode(storage, full, true);
            assert_eq!(
                legacy,
                shader_source_with_material_statistics(storage, full, true, false)
            );
            let old = parse(&legacy);
            let source = shader_source_with_material_statistics(storage, full, true, true);
            let module = parse(&source);
            fragment_contract(&module, "fs_scene");
            let bindings = |m: &wgpu::naga::Module| {
                m.global_variables
                    .iter()
                    .filter_map(|(_, global)| global.binding.as_ref())
                    .filter(|binding| binding.group == 1)
                    .map(|binding| binding.binding)
                    .collect::<Vec<_>>()
            };
            let mut old_bindings = bindings(&old);
            old_bindings.sort_unstable();
            let mut new_bindings = bindings(&module);
            new_bindings.sort_unstable();
            assert_eq!(old_bindings, (0..12).chain([41]).collect::<Vec<_>>());
            assert_eq!(new_bindings, (0..14).chain([41]).collect::<Vec<_>>());
            let (sampling, size) = structure(&module, "MaterialSampling");
            assert_eq!(size, 288);
            let flags = sampling
                .iter()
                .find(|m| m.name.as_deref() == Some("stats_flags"))
                .unwrap();
            assert_eq!(flags.offset, 40);
            assert!(
                matches!(module.types[flags.ty].inner, TypeInner::Scalar(s) if s.kind == ScalarKind::Uint && s.width == 4)
            );
            assert_eq!(
                sampling
                    .iter()
                    .find(|m| m.name.as_deref() == Some("stats_pad"))
                    .unwrap()
                    .offset,
                44
            );
            assert_eq!(
                sampling
                    .iter()
                    .find(|m| m.name.as_deref() == Some("coordinates"))
                    .unwrap()
                    .offset,
                48
            );
            assert_eq!(
                u64::from(structure(&module, "SceneParams").1),
                crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE
            );
            assert_eq!(structure(&module, "MaterialParams").1, 224);
            // ShadowMask实际轻量入口没有法线/统计函数调用，统计声明不算真实Read。
            let shadow = &module
                .entry_points
                .iter()
                .find(|e| e.name == "fs_shadow_mask")
                .unwrap()
                .function;
            for statement in shadow.body.iter() {
                if let wgpu::naga::Statement::Call { function, .. } = statement {
                    let name = module.functions[*function].name.as_deref();
                    assert!(!matches!(
                        name,
                        Some(
                            "surface_texture_normal_variance"
                                | "normal_moment_texture_variance"
                                | "surface_normal_and_frame"
                        )
                    ));
                }
            }
        }
    }
}
