//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_scattering_coefficients() {
    let coeff = ScatteringCoefficients::new(0.1, 0.01, 0.5);
    assert_eq!(coeff.scattering, 0.1);
    assert_eq!(coeff.absorption, 0.01);
    assert_eq!(coeff.extinction, 0.11);
    assert_eq!(coeff.anisotropy, 0.5);
}

#[test]
fn test_phase_function() {
    let coeff = ScatteringCoefficients::new(0.1, 0.01, 0.0);
    let phase = coeff.phase_function(1.0);
    assert!(phase > 0.0);
}

#[test]
fn test_ray_marching_params() {
    let params = RayMarchingParams::new(64, 100.0);
    assert_eq!(params.step_count, 64);
    assert_eq!(params.max_distance, 100.0);
    assert!((params.step_size() - 1.5625).abs() < 0.001);
}

#[test]
fn test_volume_settings() {
    let settings = VolumeSettings::new().with_density_scale(2.0);
    assert_eq!(settings.density_scale, 2.0);
}

#[test]
fn test_point_light_creation() {
    let light = VolumetricLight::point(Vec3::ZERO, Vec3::ONE, 1.0, 10.0);
    assert_eq!(light.position(), Vec3::ZERO);
    assert_eq!(light.intensity(), 1.0);
    assert_eq!(light.range(), 10.0);
}

#[test]
fn test_spot_light_creation() {
    let light = VolumetricLight::spot(
        Vec3::ZERO,
        Vec3::new(0.0, -1.0, 0.0),
        Vec3::ONE,
        1.0,
        10.0,
        0.5,
        1.0,
    );
    assert!(light.direction.is_some());
}

#[test]
fn test_point_light_attenuation() {
    let light = VolumetricLight::point(Vec3::ZERO, Vec3::ONE, 1.0, 10.0);

    let atten_center = light.calculate_attenuation(Vec3::ZERO);
    let atten_edge = light.calculate_attenuation(Vec3::new(10.0, 0.0, 0.0));
    let atten_outside = light.calculate_attenuation(Vec3::new(15.0, 0.0, 0.0));

    assert!(atten_center > 0.9);
    assert!(atten_edge < 0.1);
    assert_eq!(atten_outside, 0.0);
}

#[test]
fn test_volumetric_lighting() {
    let settings = VolumeSettings::new();
    let mut system = VolumetricLighting::new(settings);

    system.add_light(VolumetricLight::point(Vec3::ZERO, Vec3::ONE, 1.0, 10.0));

    assert_eq!(system.light_count(), 1);
}

#[test]
fn test_ray_march() {
    let settings = VolumeSettings::new();
    let mut system = VolumetricLighting::new(settings);

    system.add_light(VolumetricLight::point(
        Vec3::new(0.0, 5.0, 0.0),
        Vec3::ONE,
        10.0,
        20.0,
    ));

    let result = system.ray_march(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0).normalize(), 10.0);

    assert!(result.length() > 0.0);
}

#[test]
fn test_clear_lights() {
    let settings = VolumeSettings::new();
    let mut system = VolumetricLighting::new(settings);

    system.add_light(VolumetricLight::point(Vec3::ZERO, Vec3::ONE, 1.0, 10.0));
    assert_eq!(system.light_count(), 1);

    system.clear_lights();
    assert_eq!(system.light_count(), 0);
}
