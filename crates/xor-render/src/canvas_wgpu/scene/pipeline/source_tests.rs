//! 完整生产组装的整数ABI；CPU Naga合同只证明布局/合法性，不替代实际GPU。
use super::*;
use wgpu::naga::{Binding, ScalarKind, TypeInner, VectorSize};

fn structure<'a>(
    module: &'a wgpu::naga::Module,
    name: &str,
) -> (&'a [wgpu::naga::StructMember], u32) {
    let (_, ty) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some(name))
        .unwrap();
    let TypeInner::Struct { members, span } = &ty.inner else {
        panic!("{name}必须为结构体")
    };
    (members, *span)
}

fn integer_vector(
    module: &wgpu::naga::Module,
    member: &wgpu::naga::StructMember,
    size: VectorSize,
) {
    assert!(matches!(module.types[member.ty].inner,
        TypeInner::Vector { size: actual, scalar } if actual == size && scalar.kind == ScalarKind::Uint && scalar.width == 4));
}

#[path = "source_tests/clearcoat.rs"]
mod clearcoat;
#[path = "source_tests/normal_sampling.rs"]
mod normal_sampling;
#[path = "source_tests/specular.rs"]
mod specular;
#[path = "source_tests/specular_textures.rs"]
mod specular_textures;

#[path = "source_tests/normal_moments.rs"]
mod normal_moments;
#[path = "source_tests/normal_statistics.rs"]
mod normal_statistics;
#[path = "source_tests/shadow_receiver.rs"]
mod shadow_receiver;
#[path = "source_tests/specular_aa.rs"]
mod specular_aa;

#[test]
fn both_production_shader_entries_parse_and_validate_without_a_device() {
    for (storage, full_environment) in [(true, true), (false, true), (true, false), (false, false)]
    {
        for cascades in [false, true] {
            let source = shader_source_with_shadow_mode(storage, full_environment, cascades);
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
            for function in ["stable_normalize", "scaled_tangent_normal"] {
                assert!(module
                    .functions
                    .iter()
                    .any(|(_, f)| f.name.as_deref() == Some(function)));
            }
            let (material, material_span) = structure(&module, "MaterialParams");
            assert_eq!(material_span, 224);
            assert_eq!(
                material
                    .iter()
                    .find(|m| m.name.as_deref() == Some("pbr"))
                    .unwrap()
                    .offset,
                32
            );
            // pbr.z/w仍分别承载AO strength和signed normal.scale，不增加任何Shader资源/ABI。
            assert!(source.contains("material.pbr.z"));
            assert!(source.contains("material.pbr.w"));
            let (sampling, sampling_span) = structure(&module, "MaterialSampling");
            assert_eq!(sampling_span, 288);
            let (coordinates, coordinate_span) = structure(&module, "TextureCoordinates");
            assert_eq!(coordinate_span, 32);
            assert_eq!(
                coordinates.iter().map(|m| m.offset).collect::<Vec<_>>(),
                [0, 12, 16, 28]
            );
            assert_eq!(
                sampling.iter().map(|m| m.offset).collect::<Vec<_>>(),
                [0, 16, 32, 48, 208]
            );
            assert!(module
                .global_variables
                .iter()
                .any(
                    |(_, global)| global.name.as_deref() == Some("material_sampling")
                        && global.binding
                            == Some(wgpu::naga::ResourceBinding {
                                group: 1,
                                binding: 7
                            })
                ));
            let (params, span) = structure(&module, "SceneParams");
            assert_eq!(
                u64::from(span),
                crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE
            );
            for (name, offset) in [
                ("directional_direction", 144),
                ("directional_radiance", 160),
                ("light_counts", 368),
                ("canvas_clear_color", 480),
                ("local_illumination_masks", 496),
                ("ray_reconstruction_matrix", 512),
                ("fog_color_opacity", 576),
                ("fog_density_height", 592),
                ("fog_distance", 608),
                ("sky_solar_illuminance", 616),
                ("viewport_rect", 624),
                ("shader_frame", 640),
                ("sky_sun", 656),
                ("sky_moon", 672),
                ("cloud_layer", 688),
                ("cloud_wind", 704),
                ("weather_surface", 720),
                ("weather_light", 736),
                ("celestial", 752),
            ] {
                assert_eq!(
                    params
                        .iter()
                        .find(|m| m.name.as_deref() == Some(name))
                        .unwrap()
                        .offset,
                    offset
                );
            }
            integer_vector(
                &module,
                params
                    .iter()
                    .find(|m| m.name.as_deref() == Some("local_illumination_masks"))
                    .unwrap(),
                VectorSize::Quad,
            );
            let (directional, span) = structure(&module, "DirectionalVector");
            assert_eq!(span, 16);
            assert_eq!(directional[1].offset, 12);
            assert!(
                matches!(module.types[directional[1].ty].inner, TypeInner::Scalar(scalar) if scalar.kind == ScalarKind::Uint && scalar.width == 4)
            );
            let (light, span) = structure(&module, "LocalLight");
            assert_eq!(span, 64);
            assert_eq!(light[3].offset, 48);
            integer_vector(&module, &light[3], VectorSize::Quad);
            let (output, _) = structure(&module, "SceneOutput");
            assert_eq!(
                output
                    .iter()
                    .filter(|m| matches!(m.binding, Some(Binding::Location { .. })))
                    .count(),
                8
            );
            integer_vector(&module, output.last().unwrap(), VectorSize::Bi);
            if !storage {
                let (input, _) = structure(&module, "SceneInput");
                integer_vector(
                    &module,
                    input
                        .iter()
                        .find(|m| m.name.as_deref() == Some("layers"))
                        .unwrap(),
                    VectorSize::Quad,
                );
            }
            if cascades {
                let (csm, span) = structure(&module, "ShadowCsmParams");
                assert_eq!(span, 400);
                assert_eq!(
                    csm.iter().map(|m| m.offset).collect::<Vec<_>>(),
                    [0, 256, 272, 288, 352, 368, 384]
                );
                assert_eq!(structure(&module, "ShadowSliceSelector").1, 16);
                for (binding, name) in [(7, "shadow_csm"), (8, "shadow_selector")] {
                    assert!(module
                        .global_variables
                        .iter()
                        .any(|(_, g)| g.name.as_deref() == Some(name)
                            && g.binding
                                == Some(wgpu::naga::ResourceBinding { group: 2, binding })));
                }
            } else {
                assert!(!source.contains("var<uniform> shadow_csm"));
            }
        }
    }
}
