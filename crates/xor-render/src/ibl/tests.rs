//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_ibl_environment_new() {
    let env = IblEnvironment::new(1, 2, 3);
    assert_eq!(env.irradiance_map, 1);
    assert_eq!(env.prefiltered_map, 2);
    assert_eq!(env.brdf_lut, 3);
    assert_eq!(env.intensity, 1.0);
    assert_eq!(env.rotation, 0.0);
    assert!(env.is_active());
}

#[test]
fn test_ibl_environment_builder() {
    let env = IblEnvironment::new(1, 2, 3)
        .with_intensity(2.0)
        .with_rotation(1.57);

    assert_eq!(env.intensity, 2.0);
    assert_eq!(env.rotation, 1.57);
}

#[test]
fn test_ibl_environment_inactive() {
    let env = IblEnvironment::new(1, 2, 3).with_intensity(0.0);
    assert!(!env.is_active());
}

#[test]
fn test_ibl_diffuse() {
    let diffuse = IblDiffuse::new([0.0, 1.0, 0.0], [0.8, 0.8, 0.8], 1.0);
    assert_eq!(diffuse.normal, [0.0, 1.0, 0.0]);
    assert_eq!(diffuse.albedo, [0.8, 0.8, 0.8]);
    assert_eq!(diffuse.ao, 1.0);
}

#[test]
fn test_ibl_specular() {
    let specular = IblSpecular::new(
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.04, 0.04, 0.04],
        0.5,
        1.0,
    );
    assert_eq!(specular.normal, [0.0, 1.0, 0.0]);
    assert_eq!(specular.roughness, 0.5);
}

#[test]
fn test_estimate_ibl_preview() {
    let env = IblEnvironment::new(1, 2, 3).with_intensity(1.0);
    let diffuse = IblDiffuse::new([0.0, 1.0, 0.0], [0.8, 0.8, 0.8], 1.0);
    let specular = IblSpecular::new(
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.04, 0.04, 0.04],
        0.5,
        1.0,
    );

    let result = estimate_ibl_preview(&env, &diffuse, &specular);
    assert!(result[0] >= 0.0);
    assert!(result[1] >= 0.0);
    assert!(result[2] >= 0.0);
}

#[test]
fn test_estimate_ibl_preview_inactive() {
    let env = IblEnvironment::new(1, 2, 3).with_intensity(0.0);
    let diffuse = IblDiffuse::new([0.0, 1.0, 0.0], [0.8, 0.8, 0.8], 1.0);
    let specular = IblSpecular::new(
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.04, 0.04, 0.04],
        0.5,
        1.0,
    );

    let result = estimate_ibl_preview(&env, &diffuse, &specular);
    assert_eq!(result, [0.0, 0.0, 0.0]);
}

#[test]
fn test_generate_brdf_preview_lut() {
    let lut = generate_brdf_preview_lut(16);
    assert_eq!(lut.len(), 16 * 16);

    // Check that values are in valid range
    for entry in &lut {
        assert!(entry[0] >= 0.0 && entry[0] <= 1.0);
        assert!(entry[1] >= 0.0 && entry[1] <= 1.0);
    }
}

#[test]
fn test_generate_brdf_preview_lut_corners() {
    let lut = generate_brdf_preview_lut(16);

    // First entry (low n_dot_v, low roughness)
    let first = lut[0];
    assert!(first[0] >= 0.0);

    // Last entry (high n_dot_v, high roughness)
    let last = lut[lut.len() - 1];
    assert!(last[0] >= 0.0);
}
