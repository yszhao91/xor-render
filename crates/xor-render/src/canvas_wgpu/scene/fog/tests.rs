//! 正式Shader族与实际ABI合同；不拿源字符串代替像素证据。
use super::*;
use crate::canvas_wgpu::scene::pipeline;
fn validate(source: &str) -> wgpu::naga::Module {
    let m = wgpu::naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&m)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    m
}
#[test]
fn analytic_height_fog_all_final_hdr_families_validate_same_scene_abi() {
    for storage in [false, true] {
        for full in [false, true] {
            for family in 0..8 {
                let raw = pipeline::source_surface_layers::compose_with_lightmaps(
                    storage,
                    full,
                    false,
                    crate::production::SpecularAaMode::Disabled,
                    family,
                    false,
                    false,
                    false,
                    false,
                    false,
                );
                let final_source = source::finalize(&raw);
                let m = validate(&final_source);
                let (_, ty) = m
                    .types
                    .iter()
                    .find(|(_, t)| t.name.as_deref() == Some("SceneParams"))
                    .unwrap();
                let wgpu::naga::TypeInner::Struct { members, span } = &ty.inner else {
                    panic!()
                };
                assert_eq!(
                    u64::from(*span),
                    crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE
                );
                for (name, offset) in [
                    ("fog_color_opacity", 576),
                    ("fog_density_height", 592),
                    ("fog_distance", 608),
                ] {
                    assert_eq!(
                        members
                            .iter()
                            .find(|v| v.name.as_deref() == Some(name))
                            .unwrap()
                            .offset,
                        offset
                    );
                }
                let fragment = m
                    .entry_points
                    .iter()
                    .find(|p| p.name == "fs_scene")
                    .unwrap();
                assert_eq!(fragment.stage, wgpu::naga::ShaderStage::Fragment);
                assert!(
                    m.functions
                        .iter()
                        .any(|(_, f)| f.name.as_deref() == Some("fog_query"))
                );
                if family & 4 != 0 {
                    assert!(final_source.contains("fog_surface_color(lit,input)+fog_transport"));
                    assert!(
                        !final_source.contains("/max(near.transmittance"),
                        "不能除以趋零透射率"
                    );
                }
            }
        }
    }
}
#[test]
fn analytic_height_fog_particle_is_same_kernel_and_320_bytes_without_scattering_per_sprite() {
    let source = source::particle_source();
    let m = validate(&source);
    let (_, t) = m
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("View"))
        .unwrap();
    let wgpu::naga::TypeInner::Struct { span, members } = &t.inner else {
        panic!()
    };
    assert_eq!(*span, 320);
    assert_eq!(
        members
            .iter()
            .find(|v| v.name.as_deref() == Some("fog_color_opacity"))
            .unwrap()
            .offset,
        272
    );
    assert!(source.contains("input.color.rgb*alpha*fog.transmittance"));
    assert!(!source.contains("+fog.scattering"));
    assert_eq!(FogUniform::from_input(None), FogUniform::default());
}
