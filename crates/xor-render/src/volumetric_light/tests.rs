//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;
use crate::light::LightColor;

#[test]
fn test_volumetric_light_config_default() {
    let config = VolumetricLightConfig::default();
    assert_eq!(config.num_samples, 32);
    assert_eq!(config.scattering, 0.5);
    assert_eq!(config.attenuation, 0.1);
    assert_eq!(config.density, 1.0);
    assert_eq!(config.max_distance, 100.0);
}

#[test]
fn test_volumetric_light_config_high_quality() {
    let config = VolumetricLightConfig::high_quality();
    assert_eq!(config.num_samples, 64);
}

#[test]
fn test_volumetric_light_config_low_quality() {
    let config = VolumetricLightConfig::low_quality();
    assert_eq!(config.num_samples, 16);
    assert_eq!(config.max_distance, 50.0);
}

#[test]
fn test_volumetric_light_config_builder() {
    let config = VolumetricLightConfig::new()
        .with_samples(48)
        .with_scattering(0.7)
        .with_attenuation(0.2)
        .with_density(1.5)
        .with_max_distance(150.0);

    assert_eq!(config.num_samples, 48);
    assert_eq!(config.scattering, 0.7);
    assert_eq!(config.attenuation, 0.2);
    assert_eq!(config.density, 1.5);
    assert_eq!(config.max_distance, 150.0);
}

#[test]
fn test_volumetric_light_directional_creation() {
    let config = VolumetricLightConfig::default();
    let vol_light = VolumetricLight::directional(config);

    assert_eq!(vol_light.light_type(), VolumetricLightType::Directional);
    assert!(vol_light.is_enabled());
}

#[test]
fn test_volumetric_light_point_creation() {
    let config = VolumetricLightConfig::default();
    let vol_light = VolumetricLight::point(config);

    assert_eq!(vol_light.light_type(), VolumetricLightType::Point);
    assert!(vol_light.is_enabled());
}

#[test]
fn test_volumetric_light_spot_creation() {
    let config = VolumetricLightConfig::default();
    let vol_light = VolumetricLight::spot(config);

    assert_eq!(vol_light.light_type(), VolumetricLightType::Spot);
    assert!(vol_light.is_enabled());
}

#[test]
fn test_volumetric_light_enable_disable() {
    let config = VolumetricLightConfig::default();
    let mut vol_light = VolumetricLight::directional(config);

    assert!(vol_light.is_enabled());

    vol_light.set_enabled(false);
    assert!(!vol_light.is_enabled());

    vol_light.set_enabled(true);
    assert!(vol_light.is_enabled());
}

#[test]
fn test_compute_directional_disabled() {
    let config = VolumetricLightConfig::default();
    let mut vol_light = VolumetricLight::directional(config);
    vol_light.set_enabled(false);

    let light = DirectionalLight::new([0.0, -1.0, 0.0], LightColor::white(1.0));
    let result = vol_light.compute_directional(&light, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);

    assert_eq!(result, [0.0, 0.0, 0.0]);
}

#[test]
fn test_compute_directional_basic() {
    let config = VolumetricLightConfig::new().with_samples(8);
    let vol_light = VolumetricLight::directional(config);

    let light = DirectionalLight::new([0.0, -1.0, 0.0], LightColor::white(1.0));
    let result = vol_light.compute_directional(&light, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);

    // 应该有非零的光照贡献
    assert!(result[0] > 0.0 || result[1] > 0.0 || result[2] > 0.0);
}

#[test]
fn test_compute_point_disabled() {
    let config = VolumetricLightConfig::default();
    let mut vol_light = VolumetricLight::point(config);
    vol_light.set_enabled(false);

    let light = PointLight::new([0.0, 5.0, 0.0], LightColor::white(1.0), 10.0);
    let result = vol_light.compute_point(&light, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);

    assert_eq!(result, [0.0, 0.0, 0.0]);
}

#[test]
fn test_compute_point_basic() {
    let config = VolumetricLightConfig::new().with_samples(8);
    let vol_light = VolumetricLight::point(config);

    let light = PointLight::new([0.0, 5.0, 0.0], LightColor::white(1.0), 10.0);
    let result = vol_light.compute_point(&light, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);

    // 应该有非零的光照贡献
    assert!(result[0] > 0.0 || result[1] > 0.0 || result[2] > 0.0);
}

#[test]
fn test_compute_spot_disabled() {
    let config = VolumetricLightConfig::default();
    let mut vol_light = VolumetricLight::spot(config);
    vol_light.set_enabled(false);

    let light = SpotLight::new(
        [0.0, 5.0, 0.0],
        [0.0, -1.0, 0.0],
        LightColor::white(1.0),
        10.0,
        0.5,
        0.8,
    );
    let result = vol_light.compute_spot(&light, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);

    assert_eq!(result, [0.0, 0.0, 0.0]);
}

#[test]
fn test_compute_spot_basic() {
    let config = VolumetricLightConfig::new().with_samples(8);
    let vol_light = VolumetricLight::spot(config);

    let light = SpotLight::new(
        [0.0, 5.0, 0.0],
        [0.0, -1.0, 0.0],
        LightColor::white(1.0),
        10.0,
        0.5,
        0.8,
    );
    let result = vol_light.compute_spot(&light, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);

    // 应该有非零的光照贡献
    assert!(result[0] > 0.0 || result[1] > 0.0 || result[2] > 0.0);
}

#[test]
fn test_phase_function() {
    // 前向散射（cos_angle = 1.0）
    let forward = phase_function(1.0, 0.5);
    assert!(forward > 0.0);

    // 后向散射（cos_angle = -1.0）
    let backward = phase_function(-1.0, 0.5);
    assert!(backward > 0.0);

    // 各向同性散射（g = 0.0）
    let isotropic = phase_function(0.0, 0.0);
    assert!((isotropic - 1.0 / (4.0 * std::f32::consts::PI)).abs() < 0.001);
}

#[test]
fn test_normalize() {
    let v = [3.0, 4.0, 0.0];
    let normalized = normalize(v);
    assert!((normalized[0] - 0.6).abs() < 0.001);
    assert!((normalized[1] - 0.8).abs() < 0.001);
    assert!((normalized[2] - 0.0).abs() < 0.001);
}

#[test]
fn test_length() {
    let v = [3.0, 4.0, 0.0];
    let len = length(v);
    assert!((len - 5.0).abs() < 0.001);
}

#[test]
fn test_dot() {
    let a = [1.0, 0.0, 0.0];
    let b = [0.0, 1.0, 0.0];
    assert_eq!(dot(a, b), 0.0);

    let c = [1.0, 2.0, 3.0];
    let d = [4.0, 5.0, 6.0];
    assert_eq!(dot(c, d), 32.0);
}
