//! 专用module的真实Naga合同；普通源/材质UV/覆盖字段不得被占用。
use super::*;
use crate::canvas_wgpu::scene::{alpha_coverage, fog, pipeline};
use crate::production::SpecularAaMode;

fn valid(source: &str) {
    let module = wgpu::naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{e:?}"));
}

#[test]
fn contour_source_preserves_base_material_contract_and_both_storage_coverage_layouts() {
    for storage in [false, true] {
        for full in [false, true] {
            for coverage in [false, true] {
                for quality in [
                    SpecularAaMode::Disabled,
                    SpecularAaMode::GeometricAndTexture,
                ] {
                    let base = pipeline::shader_source_with_material_quality(
                        storage, full, false, quality,
                    );
                    let final_source =
                        alpha_coverage::source::compose(&fog::source::finalize(&base), coverage);
                    let contour = decorate(&final_source);
                    assert!(!final_source.contains("AUTHOR_CONTOUR_MASK"));
                    assert!(
                        !final_source
                            .contains("@location(10) @interpolate(linear) author_barycentric")
                    );
                    assert!(
                        contour.contains("@location(10) @interpolate(linear) author_barycentric")
                    );
                    assert!(contour.contains("output.uv = input.uv;"));
                    assert!(
                        contour
                            .contains("shadow_flags_valid(input.layers.z) && input.layers.w == 0u")
                            || storage
                    );
                    assert_eq!(
                        contour
                            .matches("return author_contour_color(input,")
                            .count(),
                        1
                    );
                    valid(&final_source);
                    valid(&contour);
                }
            }
        }
    }
}
