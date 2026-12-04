//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_shadow_cascade_creation() {
    let cascade = ShadowCascade::new(0, 0.1, 10.0, 2048);
    assert_eq!(cascade.index, 0);
    assert_eq!(cascade.split_near, 0.1);
    assert_eq!(cascade.split_far, 10.0);
    assert_eq!(cascade.resolution, 2048);
}

#[test]
fn test_csm_creation() {
    let csm = CascadedShadowMap::new(4, 2048);
    assert_eq!(csm.cascade_count(), 4);
    assert_eq!(csm.cascades[0].resolution, 2048);
    assert_eq!(csm.cascades[1].resolution, 1024);
    assert_eq!(csm.cascades[2].resolution, 512);
}

#[test]
fn test_csm_cascade_selection() {
    let csm = CascadedShadowMap::new(4, 2048);
    let cascade = csm.select_cascade(5.0);
    assert!(cascade.is_some());
}

#[test]
fn test_spherical_harmonics_zero() {
    let sh = SphericalHarmonics::zero();
    assert_eq!(sh.coefficients[0], Vec3::ZERO);
}

#[test]
fn test_sh_from_directional_light() {
    let direction = Vec3::new(0.0, 1.0, 0.0);
    let color = Vec3::new(1.0, 1.0, 1.0);
    let sh = SphericalHarmonics::from_directional_light(direction, color);
    assert_ne!(sh.coefficients[0], Vec3::ZERO);
}

#[test]
fn test_sh_evaluate() {
    let direction = Vec3::new(0.0, 1.0, 0.0);
    let color = Vec3::new(1.0, 1.0, 1.0);
    let sh = SphericalHarmonics::from_directional_light(direction, color);
    let result = sh.evaluate(Vec3::Y);
    assert!(result.length() > 0.0);
}

#[test]
fn test_sh_add() {
    let mut sh1 = SphericalHarmonics::from_directional_light(Vec3::Y, Vec3::ONE);
    let sh2 = SphericalHarmonics::from_directional_light(Vec3::X, Vec3::ONE);
    sh1.add(&sh2, 0.5);
    assert_ne!(sh1.coefficients[0], Vec3::ZERO);
}

#[test]
fn test_light_probe_creation() {
    let probe = LightProbe::new(Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(probe.position, Vec3::new(1.0, 2.0, 3.0));
    assert!(!probe.baked);
}

#[test]
fn test_light_probe_grid_creation() {
    let grid = LightProbeGrid::new([4, 4, 4], 2.0, Vec3::ZERO);
    assert_eq!(grid.probe_count(), 64);
    assert_eq!(grid.grid_size, [4, 4, 4]);
}

#[test]
fn test_light_probe_grid_sample() {
    let mut grid = LightProbeGrid::new([2, 2, 2], 1.0, Vec3::ZERO);
    grid.probes[0].sh = SphericalHarmonics::from_directional_light(Vec3::Y, Vec3::ONE);

    let sh = grid.sample(Vec3::new(0.5, 0.5, 0.5));
    assert_ne!(sh.coefficients[0], Vec3::ZERO);
}

#[test]
fn test_attenuation_curve() {
    let curve = AttenuationCurve::new(1.0, 0.09, 0.032);
    let att1 = curve.evaluate(1.0);
    let att2 = curve.evaluate(10.0);
    assert!(att1 > att2); // 距离越远衰减越大
}

#[test]
fn test_light_volume_sphere() {
    let volume = LightVolume::sphere(Vec3::ZERO, 10.0, Vec3::ONE, 1.0);
    assert_eq!(volume.shape, VolumeShape::Sphere);
    assert_eq!(volume.size, 10.0);
}

#[test]
fn test_light_volume_cone() {
    let volume = LightVolume::cone(Vec3::ZERO, Vec3::Y, 10.0, 0.5, Vec3::ONE, 1.0);
    assert_eq!(volume.shape, VolumeShape::Cone);
    assert_eq!(volume.cone_angle, 0.5);
}

#[test]
fn test_light_volume_evaluate() {
    let volume = LightVolume::sphere(Vec3::ZERO, 10.0, Vec3::ONE, 1.0);
    let point = Vec3::new(5.0, 0.0, 0.0);
    let normal = Vec3::NEG_X; // 法线指向光源方向
    let light = volume.evaluate(point, normal);
    assert!(light.length() > 0.0);
}

#[test]
fn test_light_volume_out_of_range() {
    let volume = LightVolume::sphere(Vec3::ZERO, 5.0, Vec3::ONE, 1.0);
    let point = Vec3::new(10.0, 0.0, 0.0);
    let normal = Vec3::X;
    let light = volume.evaluate(point, normal);
    assert_eq!(light, Vec3::ZERO);
}

#[test]
fn test_global_illumination_creation() {
    let gi = GlobalIllumination::new([4, 4, 4], 2.0, Vec3::ZERO);
    assert!(gi.enabled);
    assert_eq!(gi.probe_grid.probe_count(), 64);
}

#[test]
fn test_global_illumination_evaluate() {
    let gi = GlobalIllumination::new([2, 2, 2], 1.0, Vec3::ZERO);
    let indirect = gi.evaluate_indirect(Vec3::new(0.5, 0.5, 0.5), Vec3::Y);
    assert_eq!(indirect, Vec3::ZERO); // 未烘焙时为零
}
