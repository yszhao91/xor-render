use super::super::arguments::ChangeCase;
use super::*;
use xor_render::production::{ProductionFrameDiagnostics, ENVIRONMENT_COOK_ALGORITHM_REVISION};
#[test]
fn preview_and_disabled_prepare_without_io_and_preserve_source_absence() {
    for choice in [EnvironmentChoice::Preview, EnvironmentChoice::Disabled] {
        let args = Arguments {
            environment: choice,
            ..Default::default()
        };
        let prepared = prepare(&args).unwrap();
        assert!(prepared.report.is_none() && prepared.asset.is_none());
        let mut scene = CanvasSceneSnapshot::default();
        let mut assets = RenderAssetSnapshot::default();
        prepared.apply(&mut scene, &mut assets);
        assert!(assets.environments.is_empty());
        assert_eq!(
            scene.environment.mode,
            if choice == EnvironmentChoice::Preview {
                EnvironmentMode::Preview
            } else {
                EnvironmentMode::Disabled
            }
        );
    }
}
#[test]
fn hdr_stable_requires_actual_ready_and_zero_frame_events() {
    let args = Arguments {
        environment: EnvironmentChoice::Hdr,
        ..Default::default()
    };
    let mut diagnostics = ProductionFrameDiagnostics::default();
    assert!(validate_measured(&args, &diagnostics, true, 1).is_err());
    let env = &mut diagnostics.environment;
    env.recorded = true;
    env.supported_sampling = true;
    env.supported_cook = true;
    env.actual_mode = EnvironmentMode::HdrIbl;
    env.cook_algorithm_revision = Some(ENVIRONMENT_COOK_ALGORITHM_REVISION);
    env.cook_diffuse_lanes_per_output = Some(1);
    env.ready = true;
    assert!(validate_measured(&args, &diagnostics, true, 1).is_ok());
    diagnostics.environment.source_uploaded_bytes = 8;
    assert!(validate_measured(&args, &diagnostics, true, 1).is_err());
    assert!(validate_measured(&args, &diagnostics, false, 1).is_ok());
    let changing = Arguments {
        case: ChangeCase::Asset,
        ..args
    };
    assert!(validate_measured(&changing, &diagnostics, true, 1).is_ok());
}
