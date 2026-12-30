//! 真实生产源的数值资格边界及Naga跨后端合同。
use super::*;
use crate::{
    canvas_wgpu::scene::{materials::MaterialBindingKey, pipeline},
    production::{RenderAlphaMode, RenderMaterialSurface, ResolvedRenderMaterial},
};

#[test]
fn shader_specialization_preserves_material_rows_and_all_view_features() {
    for storage in [false, true] {
        for full in [false, true] {
            for cascades in [false, true] {
                for quality in [SpecularAaMode::Disabled, SpecularAaMode::Geometric] {
                    let source = pipeline::shader_source_with_material_quality(
                        storage, full, cascades, quality,
                    );
                    let source = crate::canvas_wgpu::scene::alpha_coverage::source::compose(
                        &source, storage,
                    );
                    let source = crate::canvas_wgpu::scene::fog::source::finalize(&source);
                    let product = specialize(source.clone(), true, false);
                    assert!(!product.contains("let direct_only ="));
                    let mut source = product;
                    if full {
                        receiver::specialize(&mut source);
                        let body = source
                            .split_once("fn fs_scene(")
                            .unwrap()
                            .1
                            .split_once("\n}")
                            .unwrap()
                            .0;
                        assert_eq!(body.matches("evaluate_light(").count(), 1);
                        assert!(body.contains("if dry_receiver"));
                    }
                    vertex::narrow(&mut source);
                    for name in ["BasicInput", "BasicOutput"] {
                        let fields = source
                            .split_once(&format!("struct {name} {{"))
                            .unwrap()
                            .1
                            .split_once('}')
                            .unwrap()
                            .0;
                        assert!(!fields.contains("tangent:") && !fields.contains("uv:"));
                        assert!(fields.contains("color:") && fields.contains("normal:"));
                    }
                    assert_eq!(source.contains("let direct_only ="), full);
                    let module = wgpu::naga::front::wgsl::parse_str(&source)
                        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
                    wgpu::naga::valid::Validator::new(
                        wgpu::naga::valid::ValidationFlags::all(),
                        wgpu::naga::valid::Capabilities::all(),
                    )
                    .validate(&module)
                    .unwrap();
                    for function in [
                        "apply_alpha_mask",
                        "material_specular",
                        "debug_view_mode",
                        "weather_deposition",
                        "indirect_environment",
                        "local_lighting",
                    ] {
                        assert!(module
                            .functions
                            .iter()
                            .any(|(_, f)| f.name.as_deref() == Some(function)));
                    }
                    assert!(!source.contains("textureSampleGrad("));
                }
            }
        }
    }
}

#[test]
fn unchanged_full_sample_optics_preserves_declared_extensions() {
    let source = pipeline::source::shader_source_with_shadow_mode(true, true, true);
    let source = compose(source, false);
    assert!(source.contains("return material_specular_samples(material,1.0,vec3<f32>(1.0));"));
    assert!(!source.contains("textureSampleGrad("));
    wgpu::naga::front::wgsl::parse_str(&source).unwrap();
}

#[test]
fn absent_textures_do_not_imply_opaque_or_default_optics() {
    for storage in [false, true] {
        for alpha_mode in [
            RenderAlphaMode::Opaque,
            RenderAlphaMode::Mask,
            RenderAlphaMode::Blend,
        ] {
            let mut material = ResolvedRenderMaterial::inline(
                "参数行",
                RenderMaterialSurface {
                    alpha_mode,
                    ior: Some(1.9),
                    ..Default::default()
                },
            );
            assert!(MaterialBindingKey::new(&material, storage).untextured_builtin());
            material.textures.base_color = Some("尚未驻留的真实资源".into());
            assert!(!MaterialBindingKey::new(&material, storage).untextured_builtin());
            material.textures.base_color = None;
            material.textures.normal = Some("normal".into());
            assert!(!MaterialBindingKey::new(&material, storage).untextured_builtin());
        }
    }
}
