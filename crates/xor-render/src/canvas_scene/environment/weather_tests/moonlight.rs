//! 比较方向光的照度（lx）与光线方位，独立于显示曝光及月盘着色。
use super::*;
#[test]
fn authored_moon_lux_and_new_moon_ratio_use_lunar_direction_only_at_night() {
    let mut weather = program();
    // 暗太阳不限制显式月光，旧文件缺省时仍沿用原来的裁剪行为。
    weather.sun.as_mut().unwrap().authored_lux = 0.05;
    let mut sky = CanvasAtmosphere {
        sun_direction_world: [0., -1., 0.],
        moon_direction_world: [0.6, 0.8, 0.],
        cloud_coverage: 0.,
        ..Default::default()
    };
    let mut lights = [CanvasSceneLight::new("sun", CanvasLightKind::Directional)];
    sky.moon_illuminated_fraction = 1.;
    weather.apply_light(&sky, &mut lights);
    assert_eq!(lights[0].intensity, 0.05);
    weather.full_moon_lux = Some(0.15);
    weather.new_moon_light_ratio = 0.015;
    weather.validate().unwrap();
    for (phase, lux) in [(1., 0.15), (0.5, 0.0391875), (0., 0.00225)] {
        sky.moon_illuminated_fraction = phase;
        weather.apply_light(&sky, &mut lights);
        assert!((lights[0].intensity - lux).abs() < 1e-6);
        assert_eq!(lights[0].direction, [-0.6, -0.8, 0.]);
    }
    sky.cloud_coverage = 1.;
    sky.cloud_shadow_strength = 0.;
    weather.apply_light(&sky, &mut lights);
    assert!(lights[0].intensity < 0.00225);
    sky.moon_direction_world = [0.6, -0.8, 0.];
    weather.apply_light(&sky, &mut lights);
    assert!(!lights[0].enabled);
    assert_eq!(lights[0].intensity, 0.);
    sky.sun_direction_world = [0., 1., 0.];
    sky.cloud_coverage = 0.;
    weather.apply_light(&sky, &mut lights);
    assert_eq!(lights[0].intensity, 0.05);
    assert_eq!(lights[0].direction, [0., -1., 0.]);
}
#[test]
fn legacy_moonlight_omissions_and_invalid_authors_are_checked() {
    let original = program();
    let mut json = serde_json::to_value(&original).unwrap();
    let body = json.as_object_mut().unwrap();
    body.remove("full_moon_lux");
    body.remove("new_moon_light_ratio");
    let old: CanvasWeather = serde_json::from_value(json).unwrap();
    assert_eq!(old.full_moon_lux, None);
    assert_eq!(old.new_moon_light_ratio, 0.);
    for invalid in [f32::INFINITY, -1., f32::NAN] {
        let mut a = original.clone();
        a.full_moon_lux = Some(invalid);
        assert!(a.validate().is_err());
    }
    for invalid in [-0.01, 1.01, f32::NAN] {
        let mut a = original.clone();
        a.new_moon_light_ratio = invalid;
        assert!(a.validate().is_err());
    }
}
