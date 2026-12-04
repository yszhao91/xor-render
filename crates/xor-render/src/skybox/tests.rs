//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_cubemap_skybox_creation() {
    let texture_id = AssetId::from_u64(1);
    let skybox = CubemapSkybox::new(texture_id);

    assert_eq!(skybox.cubemap_texture, texture_id);
    assert_eq!(skybox.intensity, 1.0);
    assert_eq!(skybox.rotation, 0.0);
}

#[test]
fn test_cubemap_skybox_builder() {
    let texture_id = AssetId::from_u64(1);
    let skybox = CubemapSkybox::new(texture_id)
        .with_intensity(0.8)
        .with_rotation(1.57);

    assert_eq!(skybox.intensity, 0.8);
    assert_eq!(skybox.rotation, 1.57);
}

#[test]
fn test_procedural_sky_default() {
    let params = ProceduralSkyParams::default();

    assert_eq!(params.sun_intensity, 20.0);
    assert_eq!(params.atmosphere_thickness, 1.0);
}

#[test]
fn test_procedural_sky_sunset() {
    let params = ProceduralSkyParams::sunset();

    assert!(params.sun_direction[1] < 0.5); // 太阳低于地平线
    assert_eq!(params.atmosphere_thickness, 1.5);
}

#[test]
fn test_procedural_sky_night() {
    let params = ProceduralSkyParams::night();

    assert!(params.sun_direction[1] < 0.0); // 太阳在地平线下
    assert!(params.sun_intensity < 1.0);
}

#[test]
fn test_procedural_skybox_creation() {
    let skybox = ProceduralSkybox::default_sky();
    assert_eq!(skybox.params.sun_intensity, 20.0);
}

#[test]
fn test_procedural_skybox_presets() {
    let sunset = ProceduralSkybox::sunset_sky();
    assert_eq!(sunset.params.atmosphere_thickness, 1.5);

    let night = ProceduralSkybox::night_sky();
    assert!(night.params.sun_intensity < 1.0);
}

#[test]
fn test_equirectangular_skybox() {
    let texture_id = AssetId::from_u64(2);
    let skybox = EquirectangularSkybox::new(texture_id)
        .with_intensity(1.2)
        .with_rotation(std::f32::consts::PI);

    assert_eq!(skybox.texture, texture_id);
    assert_eq!(skybox.intensity, 1.2);
    assert_eq!(skybox.rotation, std::f32::consts::PI);
}

#[test]
fn test_skybox_enum() {
    let texture_id = AssetId::from_u64(1);

    let cubemap = Skybox::cubemap(texture_id);
    assert_eq!(cubemap.skybox_type(), SkyboxType::Cubemap);

    let procedural = Skybox::procedural(ProceduralSkyParams::default());
    assert_eq!(procedural.skybox_type(), SkyboxType::Procedural);

    let equirect = Skybox::equirectangular(texture_id);
    assert_eq!(equirect.skybox_type(), SkyboxType::Equirectangular);
}

#[test]
fn test_procedural_params_builder() {
    let params = ProceduralSkyParams::new()
        .with_sun_direction([1.0, 0.0, 0.0])
        .with_sun_intensity(25.0)
        .with_atmosphere_thickness(2.0);

    assert_eq!(params.sun_direction, [1.0, 0.0, 0.0]);
    assert_eq!(params.sun_intensity, 25.0);
    assert_eq!(params.atmosphere_thickness, 2.0);
}

#[test]
fn test_intensity_clamping() {
    let skybox = CubemapSkybox::new(AssetId::from_u64(1)).with_intensity(-1.0);

    assert_eq!(skybox.intensity, 0.0); // 应该被限制为 0
}

#[test]
fn test_atmosphere_thickness_clamping() {
    let params = ProceduralSkyParams::new().with_atmosphere_thickness(15.0);

    assert_eq!(params.atmosphere_thickness, 10.0); // 应该被限制为 10
}
