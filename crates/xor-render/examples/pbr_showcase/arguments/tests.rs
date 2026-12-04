//! 世界展示必须显式开启；非法坐标或预算在模型/设备加载之前拒绝。
use super::*;
fn arguments(extra: &[&str]) -> Result<Arguments, String> {
    parse(
        ["--model", "model.gltf", "--environment", "studio.hdr"]
            .into_iter()
            .chain(extra.iter().copied())
            .map(str::to_string),
    )
}
#[test]
fn pbr_world_arguments_default_keeps_local_entry_and_requires_explicit_world_budget_scope() {
    assert_eq!(arguments(&[]).unwrap().world_origin, None);
    assert!(arguments(&["--world-error", "0.0001"]).is_err());
    let world = arguments(&[
        "--world-origin",
        "100000,-100000,50000",
        "--world-error",
        "0.0001",
    ])
    .unwrap();
    assert_eq!(world.world_origin, Some([100_000.0, -100_000.0, 50_000.0]));
    assert_eq!(world.world_maximum_local_error, 0.0001);
}
#[test]
fn pbr_world_arguments_reject_nonfinite_malformed_and_nonpositive_inputs() {
    for value in ["NaN,0,0", "1,inf,0", "1,2", "1,2,3,4", "1,x,3"] {
        assert!(arguments(&["--world-origin", value]).is_err());
    }
    for value in ["0", "-1", "NaN", "inf"] {
        assert!(arguments(&["--world-origin", "100000,0,0", "--world-error", value]).is_err());
    }
}

#[test]
fn pbr_taa_arguments_are_explicit_and_preserve_msaa_world_and_single_frame_defaults() {
    let defaults = arguments(&[]).unwrap();
    assert!(!defaults.taa);
    assert!(defaults.msaa);
    assert_eq!(
        super::super::runner::frames::count(xor_render::production::TemporalAaMode::Disabled),
        1
    );
    let active = arguments(&["--taa", "--no-msaa", "--world-origin", "100000,0,0"]).unwrap();
    assert!(active.taa);
    assert!(!active.msaa);
    assert_eq!(active.world_origin, Some([100000.0, 0.0, 0.0]));
    assert_eq!(
        super::super::runner::frames::count(xor_render::production::TemporalAaMode::Taa),
        8
    );
    assert!(arguments(&["--taa", "true"]).is_err());
}

#[test]
fn pbr_specular_aa_is_explicit_and_preserves_taa_world_and_material_defaults() {
    assert!(!arguments(&[]).unwrap().specular_aa);
    let options = arguments(&[
        "--specular-aa",
        "--taa",
        "--no-msaa",
        "--world-origin",
        "100000,0,0",
    ])
    .unwrap();
    assert!(options.specular_aa && options.taa);
    assert!(!options.msaa);
    assert_eq!(options.world_origin, Some([100000., 0., 0.]));
    assert!(arguments(&["--specular-aa", "true"]).is_err());
}

#[test]
fn normal_statistics_arguments_opt_in_is_valueless_and_composes_with_existing_modes() {
    assert!(!arguments(&[]).unwrap().normal_statistics);
    let request = arguments(&["--normal-statistics", "--taa", "--specular-aa"]).unwrap();
    assert!(request.normal_statistics && request.taa && request.specular_aa);
    assert!(arguments(&["--normal-statistics", "true"]).is_err());
}

#[test]
fn normal_footprint_arguments_preserve_existing_inputs_and_reject_mixed_statistics_mode() {
    let defaults = arguments(&[]).unwrap();
    assert!(!defaults.normal_footprint && !defaults.normal_statistics);
    let request = arguments(&[
        "--normal-footprint",
        "--taa",
        "--specular-aa",
        "--world-origin",
        "100000,0,0",
    ])
    .unwrap();
    assert!(request.normal_footprint && request.taa && request.specular_aa);
    assert!(!request.normal_statistics);
    assert_eq!(request.world_origin, Some([100000., 0., 0.]));
    assert!(arguments(&["--normal-footprint", "true"]).is_err());
    assert!(arguments(&["--normal-statistics", "--normal-footprint"]).is_err());
    assert!(arguments(&["--normal-footprint", "--normal-statistics"]).is_err());
}
