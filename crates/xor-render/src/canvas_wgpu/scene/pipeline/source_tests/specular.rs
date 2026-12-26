//! 新作者身份/112B及生产Shader共同合同；不将Naga当实际GPU图像。
use super::*;
use crate::{
    canvas_wgpu::scene::materials::MaterialParameters,
    production::{RenderMaterialSurface, RenderMaterialTextures, SpecularAaMode},
};
#[test]
fn e77_specular_material_abi_and_all_scalar_shader_contract() {
    assert_eq!(std::mem::size_of::<MaterialParameters>(), 224);
    assert_eq!(std::mem::offset_of!(MaterialParameters, specular), 80);
    assert_eq!(std::mem::offset_of!(MaterialParameters, optics), 96);
    let old = RenderMaterialSurface::default();
    let plain = MaterialParameters::from_inline(&old, &Default::default());
    assert_eq!(plain.optics, [1.5, 0., 0., 0.]);
    assert_eq!(plain.specular, [1.; 4]);
    assert_eq!(plain.signature().len(), 56);
    let explicit = RenderMaterialTextures {
        specular: Some(Default::default()),
        ..Default::default()
    };
    assert_eq!(
        MaterialParameters::from_inline(&old, &explicit).optics[1],
        1.
    );
    assert_eq!(
        plain.signature()[..20],
        MaterialParameters::from_inline(&old, &explicit).signature()[..20]
    );
    for ior in [0., 1., 1.33, 1.5, 2.42, f32::MAX] {
        let surface = RenderMaterialSurface {
            ior: Some(ior),
            specular: Some(xor_asset::SpecularParameters {
                factor: 0.3,
                color: [30., 0., 2.],
            }),
            ..Default::default()
        };
        surface.validate_specular(&explicit).unwrap();
        MaterialParameters::from_inline(&surface, &explicit)
            .validate()
            .unwrap();
    }
    for ior in [0.5, -1., f32::INFINITY, f32::NAN] {
        let surface = RenderMaterialSurface {
            ior: Some(ior),
            ..Default::default()
        };
        assert!(surface.validate_specular(&explicit).is_err());
    }
    assert!(
        RenderMaterialSurface { unlit: true, ..old }
            .validate_specular(&explicit)
            .is_err()
    );
    for quality in [
        SpecularAaMode::Disabled,
        SpecularAaMode::GeometricAndTexture,
        SpecularAaMode::TextureFootprint,
    ] {
        for storage in [false, true] {
            for full in [false, true] {
                for coated in [false, true] {
                    let source = if coated {
                        shader_source_with_clearcoat(storage, full, true, quality)
                    } else {
                        shader_source_with_material_quality(storage, full, true, quality)
                    };
                    let module = wgpu::naga::front::wgsl::parse_str(&source)
                        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
                    wgpu::naga::valid::Validator::new(
                        wgpu::naga::valid::ValidationFlags::all(),
                        wgpu::naga::valid::Capabilities::all(),
                    )
                    .validate(&module)
                    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
                    let (members, span) = structure(&module, "MaterialParams");
                    assert_eq!(span, 224);
                    assert_eq!(
                        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                        [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208]
                    );
                    assert!(source.contains("dielectric_specular_fresnel"));
                    assert_eq!(
                        source.contains("const INDEPENDENT_LIGHT_LOBES = true;"),
                        coated
                    );
                    let fs = &source[source.find("fn fs_scene(").unwrap()..];
                    assert!(
                        fs.find("material_specular(material)").unwrap()
                            > fs.find("apply_alpha_mask(material, coverage)").unwrap()
                    );
                    // scalar-only族没有任何新增贴图/采样Uniform，弱设备原路径仍成立。
                    assert!(!source.contains("@binding(23)"));
                }
            }
        }
    }
}
