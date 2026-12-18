//! CPU只证明真实WGSL/ABI与提前门禁，不证明时序画质或设备费用。
use super::pipeline;
use wgpu::naga::{AddressSpace, ImageClass, ScalarKind, TypeInner};

#[test]
fn temporal_aa_shader_validates_actual_texture_types_and_late_uniform_256_bytes() {
    for ssil in [false, true] {
        validate_shader(ssil);
    }
}

fn validate_shader(ssil: bool) {
    let source = pipeline::source(ssil);
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    let mut bindings: Vec<_> = module
        .global_variables
        .iter()
        .filter_map(|(_, value)| {
            value
                .binding
                .as_ref()
                .map(|binding| (binding.binding, value))
        })
        .collect();
    bindings.sort_by_key(|(binding, _)| *binding);
    assert_eq!(bindings.len(), 11 + usize::from(ssil));
    for (expected, (binding, value)) in bindings.iter().enumerate() {
        assert_eq!(*binding, expected as u32);
        assert_eq!(value.binding.as_ref().unwrap().group, 0);
        if expected != 10 {
            let TypeInner::Image {
                class: ImageClass::Sampled { kind, multi },
                ..
            } = &module.types[value.ty].inner
            else {
                panic!("必须是单采样纹理");
            };
            assert!(!multi);
            if expected == 9 {
                assert_eq!(value.name.as_deref(), Some("previous_reactive"));
            }
            assert_eq!(
                *kind,
                if [2, 7].contains(&expected) {
                    ScalarKind::Uint
                } else {
                    ScalarKind::Float
                }
            );
        } else {
            assert_eq!(value.name.as_deref(), Some("taa"));
            assert_eq!(value.space, AddressSpace::Uniform);
            let TypeInner::Struct { span, members } = &module.types[value.ty].inner else {
                panic!("晚Uniform必须为结构");
            };
            assert_eq!(*span, 256);
            assert_eq!(
                members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                [0, 64, 128, 144, 160, 176, 192, 208, 224, 240]
            );
        }
    }
    assert_eq!(module.entry_points.len(), 2);
}

#[test]
fn temporal_aa_texture_and_uniform_limits_reject_one_less_without_creating_resources() {
    let exact = wgpu::Limits {
        max_sampled_textures_per_shader_stage: 10,
        max_bindings_per_bind_group: 11,
        max_uniform_buffer_binding_size: 256,
        max_dynamic_uniform_buffers_per_pipeline_layout: 1,
        ..Default::default()
    };
    pipeline::validate(&exact, false).unwrap();
    assert!(pipeline::validate(&exact, true).is_err());
    let mut ssil = exact.clone();
    ssil.max_sampled_textures_per_shader_stage += 1;
    assert!(pipeline::validate(&ssil, true).is_err());
    ssil.max_bindings_per_bind_group += 1;
    pipeline::validate(&ssil, true).unwrap();
    for limits in [
        wgpu::Limits {
            max_sampled_textures_per_shader_stage: 9,
            ..exact.clone()
        },
        wgpu::Limits {
            max_bindings_per_bind_group: 10,
            ..exact.clone()
        },
        wgpu::Limits {
            max_uniform_buffer_binding_size: 255,
            ..exact.clone()
        },
        wgpu::Limits {
            max_dynamic_uniform_buffers_per_pipeline_layout: 0,
            ..exact
        },
    ] {
        assert!(matches!(
            pipeline::validate(&limits, false),
            Err(crate::canvas_wgpu::CanvasRenderError::UnsupportedTemporalAa { .. })
        ));
    }
}
