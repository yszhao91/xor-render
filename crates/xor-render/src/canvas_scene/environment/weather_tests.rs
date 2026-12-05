//! 场景天气的时刻投影与重定位。断言原作者强度、米制积分和GPU数据的共同语义。
use super::*;
use crate::canvas_scene::{
    evaluate_solar_direction, CanvasLightKind, CanvasSceneLight, CanvasSceneSnapshot,
    CanvasSolarParameters,
};
use std::sync::Arc;

fn program() -> CanvasWeather {
    CanvasWeather {
        forecast: None,
        full_moon_lux: None,
        new_moon_light_ratio: 0.,
        from: CanvasWeatherState::CLEAR,
        to: CanvasWeatherState {
            cloud_coverage: 0.8,
            rain: 0.6,
            fog: 0.4,
            wind: 1.,
            wetness: 1.,
            lightning: 0.5,
            ..CanvasWeatherState::CLEAR
        },
        transition_seconds: 8.,
        day_length_seconds: 0.,
        cloud: CanvasAtmosphere {
            wind_xz_mps: [10., -2.],
            ..Default::default()
        },
        sun: Some(CanvasWeatherSun {
            slot: 0,
            light_id: "sun".into(),
            authored_lux: 110_000.,
            solar: None,
            sky_rotation_xyzw: None,
        }),
        ambient_intensity: 1.,
        base_fog: None,
    }
}
#[test]
fn weather_transition_uses_author_lux_extinction_and_integrated_wind_at_any_host_time() {
    let p = program();
    let mut scene = CanvasSceneSnapshot {
        environment: CanvasSceneEnvironment {
            weather: Some(Arc::new(p.clone())),
            ..Default::default()
        },
        lights: vec![CanvasSceneLight::new("sun", CanvasLightKind::Directional)],
        ..Default::default()
    };
    assert!(scene.resolve_weather(0.).unwrap());
    assert_eq!(scene.lights[0].intensity, 110000.);
    assert!(!scene.resolve_weather(0.).unwrap());
    assert!(scene.resolve_weather(4.).unwrap());
    assert_eq!(scene.lights[0].intensity, 98_450.);
    let mut directional = scene.lights.clone();
    let mut shadow = scene.environment.atmosphere.unwrap();
    shadow.cloud_shadow_strength = 1.;
    p.apply_light(&shadow, &mut directional);
    assert_eq!(directional[0].intensity, 110_000.);
    shadow.cloud_shadow_strength = 0.;
    p.apply_light(&shadow, &mut directional);
    assert_eq!(directional[0].intensity, 77_000.);
    let sky = scene.environment.atmosphere.unwrap();
    assert_eq!(
        (
            sky.cloud_coverage,
            sky.rain,
            sky.wetness,
            sky.lightning_flash
        ),
        (0.4, 0.3, 0.5, 0.25)
    );
    assert!(
        (scene
            .environment
            .fog
            .as_ref()
            .unwrap()
            .attenuation_distance_m
            - 1750.)
            .abs()
            < 0.001
    );
    for (t, integral) in [(0., 0.), (4., 10.), (8., 40.), (9., 50.)] {
        let a = p.atmosphere_at(t).unwrap();
        assert_eq!(
            f64::from(a.wind_xz_mps[0]) * t - f64::from(a.cloud_wind_offset_xz_m[0]),
            integral
        );
    }
    assert!(scene.resolve_weather(9.).unwrap());
    assert!(scene.resolve_weather(0.).unwrap());
    assert_eq!(scene.lights[0].intensity, 110000.);
    assert_eq!(scene.environment.fog, None);
    assert_eq!(scene.environment.atmosphere.unwrap().rain, 0.);
    let serialized = serde_json::to_string(&scene).unwrap();
    let replay: CanvasSceneSnapshot = serde_json::from_str(&serialized).unwrap();
    assert_eq!(scene, replay);
}
#[test]
fn weather_strike_identity_survives_dropped_frames_and_expires_after_transition() {
    let mut p = program();
    for (t, id) in [
        (3.99, None),
        (4., Some(0)),
        (4.28, Some(0)),
        (15., Some(0)),
        (28.5, Some(2)),
    ] {
        assert_eq!(p.latest_lightning(t).unwrap(), id);
    }
    std::mem::swap(&mut p.from, &mut p.to);
    p.transition_seconds = 16.;
    assert_eq!(p.latest_lightning(28.).unwrap(), Some(0));
    p.transition_seconds = 4.;
    assert_eq!(p.latest_lightning(28.).unwrap(), None);
    p.transition_seconds = 0.;
    assert_eq!(p.latest_lightning(28.).unwrap(), Some(2));
    assert!(p.atmosphere_at(4.27).unwrap().lightning_flash > 0.);
    assert_eq!(p.atmosphere_at(5.).unwrap().lightning_flash, 0.);
}
#[test]
fn weather_solar_clock_selects_bound_directional_light_and_preserves_other_lights() {
    let mut p = program();
    p.day_length_seconds = 24.;
    p.transition_seconds = 0.;
    let mut solar = CanvasSolarParameters {
        year: 2024,
        month: 3,
        day: 25,
        ..Default::default()
    };
    p.sun.as_mut().unwrap().solar = Some(solar);
    p.initialize_celestial().unwrap();
    let mut lights = vec![
        CanvasSceneLight::new("sun", CanvasLightKind::Directional),
        CanvasSceneLight::new("other", CanvasLightKind::Spot),
    ];
    let other = lights[1].clone();
    let mut a = p.atmosphere_at(0.).unwrap();
    assert_eq!(
        a.sun_direction_world,
        evaluate_solar_direction(solar)
            .unwrap()
            .ray_direction
            .map(|v| -v)
    );
    p.apply_light(&a, &mut lights);
    assert_eq!(lights[0].intensity, 110000.);
    solar.local_hour = 0.;
    solar.day += 1;
    a = p.atmosphere_at(12.).unwrap();
    assert_eq!(
        a.sun_direction_world,
        evaluate_solar_direction(solar)
            .unwrap()
            .ray_direction
            .map(|v| -v)
    );
    p.apply_light(&a, &mut lights);
    assert_eq!(lights[0].direction, a.moon_direction_world.map(|x| -x));
    assert!(lights[0].enabled && lights[0].intensity > 0. && lights[0].intensity <= 0.25);
    assert_eq!(lights[1], other);
    lights[0].kind = CanvasLightKind::Spot;
    assert!(p.validate_sun(&lights).is_err());
    assert!(!p.apply_light(&a, &mut lights));
}
#[test]
fn weather_cloud_basis_survives_world_origin_rebasing_and_invalid_inputs_are_rejected() {
    use crate::canvas_world::{CanvasWorldFrame, CanvasWorldSceneSnapshot};
    let origin = [1_000_000_000.5, 1_000_000_001., -1_000_000_000.25];
    let sky = CanvasAtmosphere {
        cloud_base_height_m: origin[1] + 600.,
        ..Default::default()
    };
    let source = CanvasWorldSceneSnapshot {
        environment: CanvasSceneEnvironment {
            atmosphere: Some(sky),
            ..Default::default()
        },
        ..Default::default()
    };
    let local = CanvasWorldFrame::new(origin, 0.01)
        .unwrap()
        .localize(&source)
        .unwrap()
        .environment
        .atmosphere
        .unwrap();
    assert_eq!(local.cloud_base_height_m, 600.);
    assert_eq!(
        local.cloud_origin_xz_m,
        [origin[0], origin[2]].map(CanvasAtmosphere::centered_phase_m)
    );
    assert_eq!(source.environment.atmosphere.unwrap(), sky);
    assert_eq!(CanvasAtmosphere::centered_phase_m(-0.01), -0.01);
    assert!(CanvasSceneEnvironment {
        atmosphere: Some(CanvasAtmosphere {
            cloud_base_height_m: 1e300,
            ..sky
        }),
        ..Default::default()
    }
    .validate()
    .is_err());
    let mut p = program();
    p.to.rain = 1.0001;
    assert!(p.validate().is_err());
    p.to.rain = 0.;
    p.cloud.cloud_view_steps = 3;
    assert!(p.validate().is_err());
    p.cloud.cloud_view_steps = 6;
    p.cloud.wind_xz_mps[1] = f32::NAN;
    assert!(p.validate().is_err());
}

#[test]
fn weather_suspended_dust_adds_extinction_and_cover_remains_independent() {
    let mut p = program();
    p.from.dust = 0.5;
    p.from.dust_cover = 0.7;
    let mut scene = CanvasSceneSnapshot {
        environment: CanvasSceneEnvironment {
            weather: Some(Arc::new(p.clone())),
            ..Default::default()
        },
        ..Default::default()
    };
    scene.resolve_weather(0.).unwrap();
    let fog = scene.environment.fog.as_ref().unwrap();
    assert!((fog.attenuation_distance_m - 380.).abs() < 0.001);
    assert!((fog.color_linear[0] - 0.62).abs() < 1e-5);
    assert_eq!(scene.environment.atmosphere.unwrap().dust_cover, 0.7);
    p.from.dust = 0.;
    scene.environment.weather = Some(Arc::new(p));
    scene.resolve_weather(0.).unwrap();
    assert_eq!(scene.environment.fog, None);
    assert_eq!(scene.environment.atmosphere.unwrap().dust_cover, 0.7);
}

mod moonlight;
