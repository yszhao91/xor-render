//! 两图真实Shader所有静态族与实际96B两槽布局；实际GPU验收另列。
use super::*;
use crate::production::SpecularAaMode;
#[test]
fn e77_specular_texture_families_preserve_sampling_and_base_contract() {
    for quality in [
        SpecularAaMode::Disabled,
        SpecularAaMode::GeometricAndTexture,
        SpecularAaMode::TextureFootprint,
    ] {
        for storage in [false, true] {
            for full in [false, true] {
                for coated in [false, true] {
                    let source = shader_source_with_specular(storage, full, true, quality, coated);
                    let module = wgpu::naga::front::wgsl::parse_str(&source)
                        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
                    wgpu::naga::valid::Validator::new(
                        wgpu::naga::valid::ValidationFlags::all(),
                        wgpu::naga::valid::Capabilities::all(),
                    )
                    .validate(&module)
                    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
                    let (members, span) = structure(&module, "SpecularSampling");
                    assert_eq!(span, 128);
                    assert_eq!(
                        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                        [0, 16, 80, 96]
                    );
                    let fs = &source[source.find("fn fs_scene(").unwrap()..];
                    assert!(
                        fs.find("sample_material_specular(input").unwrap()
                            < fs.find("apply_alpha_mask(material, coverage)").unwrap()
                    );
                    let mut ordinals = module
                        .global_variables
                        .iter()
                        .filter_map(|(_, v)| v.binding.as_ref())
                        .filter(|b| b.group == 1 && b.binding >= 23)
                        .map(|b| b.binding)
                        .collect::<Vec<_>>();
                    ordinals.sort_unstable();
                    assert_eq!(ordinals, [23, 24, 25, 26, 27, 41]);
                    assert_eq!(
                        source.contains("@binding(21)"),
                        coated && quality == SpecularAaMode::GeometricAndTexture
                    );
                    assert!(source.contains("let factor=textureSampleGrad"));
                    assert!(source.contains("let color=textureSampleGrad"));
                }
            }
        }
    }
}
