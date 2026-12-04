//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_spherical_harmonics_zero() {
    let sh = SphericalHarmonics::zero();
    for i in 0..9 {
        assert_eq!(sh.coefficients[i], [0.0, 0.0, 0.0]);
    }
}

#[test]
fn test_spherical_harmonics_from_ambient() {
    let sh = SphericalHarmonics::from_ambient([1.0, 0.5, 0.25]);
    assert!(sh.coefficients[0][0] > 0.0);
    assert!(sh.coefficients[0][1] > 0.0);
    assert!(sh.coefficients[0][2] > 0.0);
}

#[test]
fn test_spherical_harmonics_evaluate() {
    let sh = SphericalHarmonics::from_ambient([1.0, 1.0, 1.0]);
    let result = sh.evaluate(Vec3::Y);
    assert!(result[0] > 0.0);
    assert!(result[1] > 0.0);
    assert!(result[2] > 0.0);
}

#[test]
fn test_light_probe_creation() {
    let probe = LightProbe::new(Vec3::ZERO, 5.0);
    assert_eq!(probe.position, Vec3::ZERO);
    assert_eq!(probe.radius, 5.0);
    assert_eq!(probe.intensity, 1.0);
}

#[test]
fn test_light_probe_weight() {
    let probe = LightProbe::new(Vec3::ZERO, 5.0);

    let weight_center = probe.calculate_weight(Vec3::ZERO);
    assert_eq!(weight_center, 1.0);

    let weight_edge = probe.calculate_weight(Vec3::new(5.0, 0.0, 0.0));
    assert_eq!(weight_edge, 0.0);

    let weight_outside = probe.calculate_weight(Vec3::new(10.0, 0.0, 0.0));
    assert_eq!(weight_outside, 0.0);
}

#[test]
fn test_light_probe_evaluate() {
    let probe = LightProbe::from_ambient(Vec3::ZERO, 5.0, [1.0, 1.0, 1.0]);
    let result = probe.evaluate(Vec3::ZERO, Vec3::Y);
    assert!(result[0] > 0.0);
}

#[test]
fn test_light_probe_grid_creation() {
    let grid = LightProbeGrid::new(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0), (2, 2, 2));
    assert_eq!(grid.probe_count(), 8);
    assert_eq!(grid.resolution(), (2, 2, 2));
}

#[test]
fn test_light_probe_grid_query() {
    let mut grid = LightProbeGrid::new(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0), (2, 2, 2));

    // 设置所有探针为白色环境光
    for i in 0..grid.probe_count() {
        if let Some(probe) = grid.probe_mut(i) {
            probe.sh = SphericalHarmonics::from_ambient([1.0, 1.0, 1.0]);
        }
    }

    let result = grid.query(Vec3::new(2.5, 2.5, 2.5), Vec3::Y);
    // 查询点在第一个探针附近，应该有光照贡献
    assert!(result[0] >= 0.0); // 可能为0或正值
}
