//! Surface必须复用主程序实际方向与单一roughness，不在附件路径重写过滤算法。
use super::source_for_quality_layout;
use crate::{canvas::CanvasAuxiliaryOutputs, production::SpecularAaMode};

#[test]
fn texture_footprint_surface_matches_main_family_and_derivatives_before_discard() {
    for storage in [false, true] {
        let outputs = CanvasAuxiliaryOutputs {
            normal_roughness: true,
            motion_vectors: true,
            ..Default::default()
        };
        let source = source_for_quality_layout(
            storage,
            true,
            true,
            outputs,
            true,
            SpecularAaMode::TextureFootprint,
        );
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        let fragment = &module
            .entry_points
            .iter()
            .find(|e| e.name == "fs_surface")
            .unwrap()
            .function;
        let calls = fragment
            .body
            .iter()
            .filter_map(|s| {
                let wgpu::naga::Statement::Call { function, .. } = s else {
                    return None;
                };
                module.functions[*function].name.as_deref()
            })
            .collect::<Vec<_>>();
        let at = |name| calls.iter().position(|f| *f == name).unwrap();
        assert!(at("geometric_specular_variance") < at("load_material"));
        assert!(at("surface_normal_and_frame") < at("surface_texture_normal_variance"));
        assert!(at("surface_texture_normal_variance") < at("filtered_specular_roughness"));
        assert!(at("surface_texture_normal_variance") < at("apply_alpha_mask"));
        assert!(at("apply_alpha_mask") < at("weather_deposition"));
        assert!(at("weather_deposition") < at("filtered_specular_roughness"));
        assert_eq!(
            calls
                .iter()
                .filter(|f| **f == "filtered_specular_roughness")
                .count(),
            1
        );
        let mut bindings = module
            .global_variables
            .iter()
            .filter_map(|(_, g)| g.binding.as_ref())
            .filter(|b| b.group == 1)
            .map(|b| b.binding)
            .collect::<Vec<_>>();
        bindings.sort_unstable();
        assert_eq!(bindings, (0..12).chain([41]).collect::<Vec<_>>());
    }
}
