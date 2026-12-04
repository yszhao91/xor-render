//! 极大/微小非零四元数都规范化；非法参数拒绝不能改变调用方输入。
use super::*;
use crate::production::EnvironmentAssetKey;
#[test]
fn environment_validation_returns_normalized_clone_at_extreme_f32_scales() {
    for value in [f32::MAX, f32::MIN_POSITIVE, f32::from_bits(1)] {
        let input = CanvasSceneEnvironment {
            rotation_xyzw: [0.0, value, 0.0, value],
            ..Default::default()
        };
        let valid = input.validate().unwrap();
        assert_eq!(input.rotation_xyzw, [0.0, value, 0.0, value]);
        assert!((f64::from(valid.rotation_xyzw[1]) - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-7);
    }
}
#[test]
fn invalid_scalar_and_selection_inputs_are_explicit_and_atomic() {
    for value in [f32::NAN, f32::INFINITY, -1.0, 65505.0] {
        let input = CanvasSceneEnvironment {
            intensity: value,
            ..Default::default()
        };
        assert_eq!(
            input.validate().unwrap_err(),
            CanvasEnvironmentError::InvalidIntensity
        );
        assert_eq!(input.intensity.to_bits(), value.to_bits());
    }
    for value in [f32::NAN, f32::INFINITY] {
        let input = CanvasSceneEnvironment {
            rotation_xyzw: [0.0, value, 0.0, 1.0],
            ..Default::default()
        };
        assert_eq!(
            input.validate().unwrap_err(),
            CanvasEnvironmentError::NonFiniteRotation
        );
    }
    let input = CanvasSceneEnvironment {
        rotation_xyzw: [0.0; 4],
        ..Default::default()
    };
    assert_eq!(
        input.validate().unwrap_err(),
        CanvasEnvironmentError::ZeroRotation
    );
    let input = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        ..Default::default()
    };
    assert_eq!(
        input.validate().unwrap_err(),
        CanvasEnvironmentError::MissingHdrAsset
    );
    let input = CanvasSceneEnvironment {
        asset_key: Some(EnvironmentAssetKey {
            namespace: " ".into(),
            key: "sky".into(),
        }),
        ..Default::default()
    };
    assert_eq!(
        input.validate().unwrap_err(),
        CanvasEnvironmentError::InvalidAssetKey
    );
}
