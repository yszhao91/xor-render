//! CPU合同只证明资格/ABI和真实生产源合法；概率/颜色及各附件正确性另由GPU读回证明。
use super::*;
use crate::canvas::CanvasAuxiliaryOutputs;
use crate::production::{
    RenderAlphaMode, RenderMaterialSurface, ResolvedRenderMaterial, SpecularAaMode,
};
use xor_asset::{
    MaterialMaskCoverage as Coverage, TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe,
};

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
fn mask_area_all_shared_main_aov_motion_shadow_sources_validate_and_attribute_fallback_is_exact() {
    for quality in [
        SpecularAaMode::Disabled,
        SpecularAaMode::TextureFootprint,
        SpecularAaMode::GeometricAndTexture,
    ] {
        for cascades in [false, true] {
            let original = super::super::pipeline::shader_source_with_material_quality(
                true, true, cascades, quality,
            );
            let composed = source::compose(&original, true);
            parse(&composed);
            assert!(composed.contains("input.coverage_seed"));
            assert!(
                composed
                    .contains("material_coverage_opacity(material, shadow_sample, input.alpha)")
            );
            assert!(composed.contains("apply_material_coverage(material, coverage"));
            assert!(composed.contains("sampled.rgb / sampled.a"));
            assert_eq!(source::compose(&original, false), original);
            let attributes = super::super::pipeline::shader_source_with_material_quality(
                false, true, cascades, quality,
            );
            assert_eq!(source::compose(&attributes, true), attributes);
            for bits in [1, 3, 7, 15] {
                let outputs = CanvasAuxiliaryOutputs {
                    depth: bits & 1 != 0,
                    normal_roughness: bits & 2 != 0,
                    object_id: bits & 4 != 0,
                    motion_vectors: bits & 8 != 0,
                };
                let base = super::super::surface_outputs::test_author_surface_source(
                    true,
                    true,
                    cascades,
                    outputs,
                    bits & 8 != 0,
                    quality,
                );
                let composed = source::compose(&base, true);
                parse(&composed);
                assert!(composed.contains("vertex.coverage_local"));
                assert!(
                    composed
                        .contains("material_coverage_opacity(material, sampled, input.color.a)")
                );
            }
        }
        let local = super::super::local_shadows::shader::source(true, quality);
        let composed = source::compose(&local, true);
        parse(&composed);
        assert!(
            composed.contains("material_coverage_opacity(material, shadow_sample, input.alpha)")
        );
        assert!(composed.contains("apply_material_coverage(material, coverage"));
    }
}

#[test]
fn mask_area_material_recipe_and_cold_static_qualification_are_strict() {
    let mut material = ResolvedRenderMaterial::inline(
        "area",
        RenderMaterialSurface {
            mask_coverage: Coverage::AreaHash,
            alpha_mode: RenderAlphaMode::Mask,
            base_color: [1., 1., 1., 0.75],
            alpha_cutoff: 0.5,
            ..Default::default()
        },
    );
    let probability = |factor| {
        Some(
            TextureMipProvenance::for_recipe(TextureMipRecipe::Color {
                alpha: TextureAlphaFilter::mask_area_probability(0.5, factor).unwrap(),
            })
            .unwrap(),
        )
    };
    qualification::validate_material(&material, probability(0.75)).unwrap();
    assert!(qualification::validate_material(&material, None).is_err());
    assert!(qualification::validate_material(&material, probability(1.)).is_err());
    material.surface.mask_coverage = Coverage::HardCutoff;
    assert!(qualification::validate_material(&material, probability(0.75)).is_err());
    material.surface.mask_coverage = Coverage::AreaHash;
    material.surface.alpha_mode = RenderAlphaMode::Blend;
    assert!(qualification::validate_material(&material, probability(0.75)).is_err());
    let object = crate::canvas_scene::CanvasSceneObject::new(
        "business-id",
        crate::canvas_scene::CanvasSceneShape::Plane,
    );
    qualification::validate_object(&object, 1.).unwrap();
    assert!(qualification::validate_object(&object, 0.99).is_err());
}
