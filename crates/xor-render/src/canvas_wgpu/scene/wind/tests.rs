//! 两个集中纯合同；Naga/边界与冷装配不冒称真实GPU或产品已验收。
use super::*;
use crate::{
    canvas_scene::CanvasWindParameters, canvas_wgpu::scene::pipeline, production::SpecularAaMode,
};
use wgpu::naga;

#[test]
fn weather_velocity_controls_displacement_without_changing_authors() {
    let recipe = recipe::WindRecipe::new(CanvasWindParameters {
        enabled: true,
        amplitude: 0.30,
        bend_height: 5.,
        ..Default::default()
    })
    .unwrap();
    let base = recipe.uniform(1., None);
    for (velocity, phase) in [([0., 0.], 0.), ([6., -8.], 0.5), ([30., -40.], 1.)] {
        let mut row = base;
        row.follow_weather(velocity);
        assert_eq!(row.bend[2], phase);
        assert_eq!(row.state[2], 1);
        if phase > 0. {
            assert_eq!(row.reserved[..2], [0.6, -0.8]);
        }
    }
    let mut trough = recipe.uniform(-1., None);
    trough.follow_weather([20., 0.]);
    assert!((trough.bend[2] - 0.24).abs() < 1e-6);
    assert_eq!(base.state[2], 0);
    assert_eq!(base.bend[2], 1.);
}

#[test]
fn e96_wind_abi_shader_phase_and_jacobian_are_one_finite_domain() {
    assert_eq!(std::mem::size_of::<abi::WindUniform>(), 64);
    assert_eq!(std::mem::offset_of!(abi::WindUniform, bend), 16);
    assert_eq!(std::mem::offset_of!(abi::WindUniform, state), 32);
    assert_eq!(std::mem::offset_of!(abi::WindUniform, reserved), 48);
    let e = layout::entry();
    assert_eq!(e.binding, 7);
    assert_eq!(e.visibility, wgpu::ShaderStages::VERTEX);
    assert!(matches!(
        e.ty,
        wgpu::BindingType::Buffer {
            has_dynamic_offset: false,
            ..
        }
    ));
    let mut l = wgpu::Limits {
        max_uniform_buffers_per_shader_stage: 5,
        ..Default::default()
    };
    layout::validate(&l, 5).unwrap();
    l.max_uniform_buffers_per_shader_stage = 4;
    assert!(layout::validate(&l, 5).is_err());
    layout::validate(&l, 4).unwrap();
    let p = CanvasWindParameters {
        enabled: true,
        direction: [3., 4.],
        amplitude: 0.25,
        root_height: -2.,
        bend_height: 4.,
        frequency_hz: 1.,
        phase_radians: 0.,
    };
    let r = recipe::WindRecipe::new(p).unwrap();
    assert_eq!(r.direction, [0.6, 0., 0.8]);
    assert_eq!(r.phase_sin(0.).unwrap(), 0.);
    assert_eq!(r.phase_sin(0.25).unwrap(), 1.);
    assert_eq!(r.phase_sin(f64::MAX).unwrap(), 0.);
    assert!(r.phase_sin(f64::NAN).is_err());
    assert!(r.phase_sin(-1.).is_err());
    let n = [0.2_f64, 0.3, 0.4];
    let t = [-0.3, 0.2, 0.];
    let d = [0.6_f64, 0., 0.8];
    // 独立f64 J及其逆转置保持正交，det恒1；不从Shader输出反推期望。
    for y in [-3., -1., 0., 1., 3.] {
        for s in [-1., 0., 1.] {
            let u = ((y - p.root_height as f64) / p.bend_height as f64).clamp(0., 1.);
            let g = if u > 0. && u < 1. {
                p.amplitude as f64 * s * 6. * u * (1. - u) / p.bend_height as f64
            } else {
                0.
            };
            let nt = [n[0], n[1] - (d[0] * n[0] + d[2] * n[2]) * g, n[2]];
            let tt = [t[0] + d[0] * t[1] * g, t[1], t[2] + d[2] * t[1] * g];
            assert!(nt.iter().zip(tt).map(|(a, b)| a * b).sum::<f64>().abs() < 1e-15);
        }
    }
    for storage in [false, true] {
        for full in [false, true] {
            for cascades in [false, true] {
                let main = shader::compose(pipeline::shader_source_with_material_quality(
                    storage,
                    full,
                    cascades,
                    SpecularAaMode::Disabled,
                ));
                validate(&main);
                assert!(main.contains(
                    "wind_current_frame(input.position,input.normal,input.tangent,model)"
                ));
                let surface =
                    shader::compose(super::super::surface_outputs::test_author_surface_source(
                        storage,
                        full,
                        cascades,
                        crate::canvas::CanvasAuxiliaryOutputs {
                            depth: true,
                            normal_roughness: true,
                            object_id: true,
                            motion_vectors: true,
                        },
                        false,
                        SpecularAaMode::Disabled,
                    ));
                validate(&surface);
                assert!(surface.contains("wind_previous_position(input.position,previous.model)"));
                let local = shader::compose(super::super::local_shadows::shader::source(
                    storage,
                    SpecularAaMode::Disabled,
                ));
                validate(&local);
            }
        }
    }
}
fn validate(source: &str) {
    let m = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&m)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    let binding = m
        .global_variables
        .iter()
        .filter(|(_, v)| {
            v.binding
                == Some(naga::ResourceBinding {
                    group: 0,
                    binding: 7,
                })
        })
        .collect::<Vec<_>>();
    assert_eq!(binding.len(), 1);
}
#[path = "tests/assembly.rs"]
mod assembly;
