//! Surface使用相同有效roughness且导数早于真实Storage/Mask可能的discard。
use super::*;

#[test]
fn surface_geometric_specular_derivatives_are_valid_before_material_and_mask() {
    let outputs = CanvasAuxiliaryOutputs {
        normal_roughness: true,
        ..Default::default()
    };
    for storage in [false, true] {
        let module = parse(&shader::source_for_layout(storage, true, false, outputs));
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
        assert!(at("load_material") < at("apply_alpha_mask"));
        assert!(at("apply_alpha_mask") < at("weather_deposition"));
        assert!(at("weather_deposition") < at("filtered_specular_roughness"));
        assert!(output(&module, "fs_surface", 0).is_some());
    }
}
