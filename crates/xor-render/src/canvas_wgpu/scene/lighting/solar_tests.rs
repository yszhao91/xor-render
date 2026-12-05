//! 太阳解析仍进原方向灯/CSM参数；夜间已有作者灯不能被默认日光重新点亮。
use super::*;
use crate::canvas_scene::{CanvasSceneLight, CanvasSolarParameters, evaluate_solar_direction};
#[test]
fn directional_daylight_retains_linear_illuminance_above_eighty_thousand_lux() {
    let mut light = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    light.color = [1.0, 0.5, 0.25];
    for (lux, gain) in [(0.0, 0.0), (80_000.0, 8.0), (110_000.0, 11.0)] {
        light.intensity = lux;
        assert_eq!(
            SceneLighting::directional_radiance(&light),
            [gain, gain * 0.5, gain * 0.25, 0.0]
        );
    }
    light.color = [65_504.0; 3];
    light.intensity = f32::MAX;
    assert!(
        SceneLighting::directional_radiance(&light)
            .iter()
            .all(|v| v.is_finite())
    );
}
#[test]
fn e99_solar_original_directional_and_shadow_use_resolved_author_and_preserve_dark_night() {
    let position = evaluate_solar_direction(CanvasSolarParameters::default()).unwrap();
    let mut scene = CanvasSceneSnapshot::default();
    let mut light = CanvasSceneLight::new("solar", CanvasLightKind::Directional);
    light.direction = position.ray_direction;
    scene.lights.push(light);
    let lighting = SceneLighting::from_snapshot(&scene, None);
    for (actual, expected) in lighting.directional_direction[..3]
        .iter()
        .zip(position.ray_direction)
    {
        assert!((actual - expected).abs() < 1e-6);
    }
    let expected_shadow = shadow_matrix(None, position.ray_direction);
    let actual = lighting.light_view_projection;
    for (actual, expected) in [actual.x_axis, actual.y_axis, actual.z_axis, actual.w_axis]
        .into_iter()
        .flat_map(|column| column.to_array())
        .zip(
            [
                expected_shadow.x_axis,
                expected_shadow.y_axis,
                expected_shadow.z_axis,
                expected_shadow.w_axis,
            ]
            .into_iter()
            .flat_map(|column| column.to_array()),
        )
    {
        assert!((actual - expected).abs() < 1e-6);
    }
    scene.lights[0].enabled = false;
    assert_eq!(
        SceneLighting::from_snapshot(&scene, None).directional_radiance,
        [0.0; 4]
    );
    scene.lights[0].enabled = true;
    scene.lights[0].intensity = 0.0;
    assert_eq!(
        SceneLighting::from_snapshot(&scene, None).directional_radiance,
        [0.0; 4]
    );
    scene.lights.clear();
    assert_ne!(
        SceneLighting::from_snapshot(&scene, None).directional_radiance,
        [0.0; 4]
    );
}
