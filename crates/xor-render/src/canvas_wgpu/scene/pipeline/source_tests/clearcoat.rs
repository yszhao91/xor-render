//! 全部固定入口的真实Naga ABI及导数先行合同；不替代Root实际GPU图像。
use super::*;
#[test]
fn clearcoat_all_fixed_families_validate_dual_statistics_and_unchanged_base_output_contract() {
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
                    let source = shader_source_with_clearcoat(storage, full, cascades, quality);
                    let module = wgpu::naga::front::wgsl::parse_str(&source)
                        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
                    wgpu::naga::valid::Validator::new(
                        wgpu::naga::valid::ValidationFlags::all(),
                        wgpu::naga::valid::Capabilities::all(),
                    )
                    .validate(&module)
                    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
                    let (material, span) = structure(&module, "MaterialParams");
                    assert_eq!(span, 224);
                    assert_eq!(
                        material
                            .iter()
                            .find(|m| m.name.as_deref() == Some("coat"))
                            .unwrap()
                            .offset,
                        64
                    );
                    assert_eq!(
                        material
                            .iter()
                            .find(|m| m.name.as_deref() == Some("lightmap_atlas"))
                            .unwrap()
                            .offset,
                        176
                    );
                    assert_eq!(material.last().unwrap().offset, 208);
                    assert_eq!(
                        material.last().unwrap().name.as_deref(),
                        Some("named_parameters")
                    );
                    assert_eq!(
                        material
                            .iter()
                            .find(|m| m.name.as_deref() == Some("coverage"))
                            .unwrap()
                            .offset,
                        192
                    );
                    assert_eq!(structure(&module, "MaterialSampling").1, 288);
                    let (coat, span) = structure(&module, "CoatSampling");
                    assert_eq!(span, 176);
                    assert_eq!(
                        coat.iter().map(|m| m.offset).collect::<Vec<_>>(),
                        [0, 16, 24, 28, 32, 128]
                    );
                    let bindings = module
                        .global_variables
                        .iter()
                        .filter_map(|(_, v)| v.binding.as_ref())
                        .filter(|b| b.group == 1)
                        .map(|b| b.binding)
                        .collect::<std::collections::BTreeSet<_>>();
                    let statistics = quality == SpecularAaMode::GeometricAndTexture;
                    assert_eq!(bindings.len(), if statistics { 24 } else { 20 });
                    for slot in [12, 13, 21, 22] {
                        assert_eq!(bindings.contains(&slot), statistics);
                    }
                    let fragment = &source[source.find("fn fs_scene(").unwrap()..];
                    assert!(
                        fragment
                            .find("geometric_specular_variance(input.normal)")
                            .unwrap()
                            < fragment.find("load_material(input)").unwrap()
                    );
                    assert!(source.contains("coat.weight*clearcoat_light_without_f"));
                    if full {
                        assert!(source.contains("clamp(dfg.x+dfg.y,0.0,1.0)"));
                    }
                    assert!(!source.contains("coat.normal_scale == 0"));
                }
            }
        }
    }
}
