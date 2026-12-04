//! 真实304B ABI、规范源族和有界权重，不通过字符串contains模拟GPU能力。
use super::*;
use crate::canvas_scene::{CanvasReflectionProbeVolume, CanvasSceneReflectionProbe};
#[test]
fn e93_probe_uniform_prefix_and_energy_weights_are_bounded() {
    use std::mem::{offset_of, size_of};
    assert_eq!(size_of::<ProbeRow>(), 112);
    assert_eq!(size_of::<ProbeParameters>(), 304);
    assert_eq!(offset_of!(ProbeParameters, header), 64);
    assert_eq!(offset_of!(ProbeParameters, probes), 80);
    assert_eq!(offset_of!(ProbeRow, capture_radius), 48);
    assert_eq!(offset_of!(ProbeRow, shape_layer_ready), 96);
    for (weights, expected) in [
        ([0., 0.], [0., 0., 1.]),
        ([0.25, 0.5], [0.25, 0.5, 0.25]),
        ([1., 1.], [0.5, 0.5, 0.]),
    ] {
        assert_eq!(geometry::normalized_weights(weights), expected);
    }
    let author = CanvasSceneReflectionProbe {
        id: "typed".into(),
        position: [3., 2., 1.],
        volume: CanvasReflectionProbeVolume::Sphere { radius: 4. },
        ..Default::default()
    };
    let row = ProbeRow::new(&author, false, 8.).unwrap();
    assert_eq!(row.world_to_probe[0], [1., 0., 0., -3.]);
    assert_eq!(row.world_to_probe[1], [0., 1., 0., -2.]);
    assert_eq!(row.world_to_probe[2], [0., 0., 1., -1.]);
    assert_eq!(row.capture_radius[3], 4.);
    assert_eq!(row.shape_layer_ready[2], 0);
}
#[test]
fn e93_probe_main_families_are_valid_wgsl_and_keep_actual_304b_layout() {
    use wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };
    for storage in [false, true] {
        for family in [0u8, 7] {
            let source = crate::canvas_wgpu::scene::pipeline::test_probe_family_source(
                storage,
                true,
                true,
                crate::production::SpecularAaMode::TextureFootprint,
                family,
                true,
                true,
                true,
                true,
            );
            let module = wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            Validator::new(ValidationFlags::all(), Capabilities::all())
                .validate(&module)
                .unwrap();
            let (_, ty) = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("EnvironmentParameters"))
                .unwrap();
            let wgpu::naga::TypeInner::Struct { members, span } = &ty.inner else {
                panic!("真实Uniform必须struct")
            };
            assert_eq!(*span, 304);
            assert_eq!(members[4].offset, 64);
            assert_eq!(members[5].offset, 80);
        }
    }
}
