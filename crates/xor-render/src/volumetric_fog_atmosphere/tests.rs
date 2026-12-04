//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_linear_fog() {
    let fog = VolumetricFog::linear(10.0, 100.0, Vec3::splat(0.5));
    assert_eq!(fog.fog_type, FogType::Linear);
    assert_eq!(fog.start_distance, 10.0);
}

#[test]
fn test_exponential_fog() {
    let fog = VolumetricFog::exponential(0.1, Vec3::splat(0.7));
    assert_eq!(fog.fog_type, FogType::Exponential);
    assert_eq!(fog.density, 0.1);
}

#[test]
fn test_exponential_squared_fog() {
    let fog = VolumetricFog::exponential_squared(0.05, Vec3::splat(0.6));
    assert_eq!(fog.fog_type, FogType::ExponentialSquared);
}

#[test]
fn test_linear_fog_factor() {
    let fog = VolumetricFog::linear(0.0, 100.0, Vec3::ZERO);
    let factor = fog.calculate_fog_factor(50.0);
    assert!((factor - 0.5).abs() < 0.01);
}

#[test]
fn test_exponential_fog_factor() {
    let fog = VolumetricFog::exponential(0.1, Vec3::ZERO);
    let factor = fog.calculate_fog_factor(10.0);
    assert!(factor > 0.0 && factor < 1.0);
}

#[test]
fn test_fog_apply() {
    let fog = VolumetricFog::linear(0.0, 100.0, Vec3::splat(0.5));
    let original = Vec3::ONE;
    let result = fog.apply(original, 50.0);
    assert!(result.x > 0.5 && result.x < 1.0);
}

#[test]
fn test_height_fog() {
    let mut fog = VolumetricFog::linear(0.0, 100.0, Vec3::ZERO);
    fog.height_falloff = 0.1;
    let factor = fog.calculate_height_fog(10.0, 50.0);
    assert!((0.0..=1.0).contains(&factor));
}

#[test]
fn test_atmospheric_scattering_creation() {
    let atmos = AtmosphericScattering::new();
    assert!(atmos.rayleigh_coefficient.length() > 0.0);
    assert!(atmos.mie_coefficient > 0.0);
}

#[test]
fn test_rayleigh_phase() {
    let atmos = AtmosphericScattering::new();
    let phase = atmos.rayleigh_phase(1.0);
    assert!(phase > 0.0);
}

#[test]
fn test_mie_phase() {
    let atmos = AtmosphericScattering::new();
    let phase = atmos.mie_phase(0.5, 0.76);
    assert!(phase > 0.0);
}

#[test]
fn test_optical_depth() {
    let atmos = AtmosphericScattering::new();
    let depth = atmos.optical_depth(1000.0, 8000.0);
    assert!(depth > 0.0 && depth < 1.0);
}

#[test]
fn test_calculate_scattering() {
    let atmos = AtmosphericScattering::new();
    let view_dir = Vec3::Y;
    let sample_point = Vec3::new(0.0, atmos.planet_radius + 1000.0, 0.0);
    let scatter = atmos.calculate_scattering(view_dir, sample_point);
    assert!(scatter.length() > 0.0);
}

#[test]
fn test_sky_color() {
    let atmos = AtmosphericScattering::new();
    let color = atmos.calculate_sky_color(Vec3::Y);
    assert!(color.length() > 0.0);
}

#[test]
fn test_volumetric_lighting_creation() {
    let vol = VolumetricLighting::new(32, 0.5);
    assert_eq!(vol.step_count, 32);
    assert_eq!(vol.step_size, 0.5);
}

#[test]
fn test_ray_march() {
    let vol = VolumetricLighting::new(16, 1.0);
    let light = vol.ray_march(Vec3::ZERO, Vec3::Y, 100.0);
    assert!(light >= 0.0);
}

#[test]
fn test_procedural_sky_creation() {
    let sky = ProceduralSky::new();
    assert_eq!(sky.time_of_day, 12.0);
}

#[test]
fn test_set_time() {
    let mut sky = ProceduralSky::new();
    sky.set_time(18.0);
    assert_eq!(sky.time_of_day, 18.0);
}

#[test]
fn test_sun_direction_noon() {
    let mut sky = ProceduralSky::new();
    sky.set_time(12.0);
    assert!(sky.atmosphere.sun_direction.y > 0.9);
}

#[test]
fn test_sun_direction_midnight() {
    let mut sky = ProceduralSky::new();
    sky.set_time(0.0);
    assert!(sky.atmosphere.sun_direction.y < -0.9);
}

#[test]
fn test_star_visibility_day() {
    let mut sky = ProceduralSky::new();
    sky.set_time(12.0);
    assert_eq!(sky.star_visibility, 0.0);
}

#[test]
fn test_star_visibility_night() {
    let mut sky = ProceduralSky::new();
    sky.set_time(0.0);
    assert_eq!(sky.star_visibility, 1.0);
}

#[test]
fn test_get_sky_color() {
    let sky = ProceduralSky::new();
    let color = sky.get_sky_color(Vec3::Y);
    assert!(color.length() > 0.0);
}

#[test]
fn test_get_star_color() {
    let mut sky = ProceduralSky::new();
    sky.set_time(0.0);
    let color = sky.get_star_color(Vec3::Y);
    assert!(color.length() >= 0.0);
}
