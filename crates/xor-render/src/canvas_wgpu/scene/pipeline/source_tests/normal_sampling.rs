//! 完整主程序真实资源/调用序及纯核边界，不拿旧m/Q模拟实际采样。
use super::*;

fn parse(source: &str) -> wgpu::naga::Module {
    let module = wgpu::naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    module
}

#[test]
fn texture_footprint_shader_uses_actual_sampler_and_one_roughness_without_extra_bindings() {
    use crate::production::SpecularAaMode;
    for storage in [false, true] {
        for full in [false, true] {
            let source = shader_source_with_material_quality(
                storage,
                full,
                true,
                SpecularAaMode::TextureFootprint,
            );
            let module = parse(&source);
            super::normal_statistics::fragment_contract(&module, "fs_scene");
            let mut bindings = module
                .global_variables
                .iter()
                .filter_map(|(_, g)| g.binding.as_ref())
                .filter(|b| b.group == 1)
                .map(|b| b.binding)
                .collect::<Vec<_>>();
            bindings.sort_unstable();
            assert_eq!(bindings, (0..12).chain([41]).collect::<Vec<_>>());
            assert_eq!(structure(&module, "MaterialSampling").1, 288);
            assert_eq!(
                u64::from(structure(&module, "SceneParams").1),
                crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE
            );
            let (_, sample) = module
                .functions
                .iter()
                .find(|(_, f)| f.name.as_deref() == Some("surface_texture_normal_variance"))
                .unwrap();
            let images = sample
                .expressions
                .iter()
                .filter_map(|(_, e)| match e {
                    wgpu::naga::Expression::ImageSample {
                        image,
                        sampler,
                        level,
                        ..
                    } => Some((image, sampler, level)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(images.len(), 1, "一个真实采样表达式在固定4×4循环内执行");
            for (handle, expected) in [
                (images[0].0, "normal_texture"),
                (images[0].1, "normal_sampler"),
            ] {
                let wgpu::naga::Expression::GlobalVariable(global) = sample.expressions[*handle]
                else {
                    panic!("必须直接消费实际作者normal绑定");
                };
                assert_eq!(
                    module.global_variables[global].name.as_deref(),
                    Some(expected)
                );
            }
            assert!(matches!(
                images[0].2,
                wgpu::naga::SampleLevel::Gradient { .. }
            ));
            // 旧入口仍产生原程序，独立选择新mode不能隐式改写Moments族。
            assert_eq!(
                shader_source_with_shadow_mode(storage, full, true),
                shader_source_with_material_quality(storage, full, true, SpecularAaMode::Disabled)
            );
            assert_eq!(
                shader_source_with_material_statistics(storage, full, true, true),
                shader_source_with_material_quality(
                    storage,
                    full,
                    true,
                    SpecularAaMode::GeometricAndTexture
                )
            );
        }
    }
    let pure = parse(include_str!("../../shaders/normal_sampling_math.wgsl"));
    assert!(pure.global_variables.is_empty());
    assert!(pure.entry_points.is_empty());
    for (_, f) in pure.functions.iter() {
        assert!(f.expressions.iter().all(|(_, e)| !matches!(
            e,
            wgpu::naga::Expression::ImageSample { .. } | wgpu::naga::Expression::Derivative { .. }
        )));
    }
}
