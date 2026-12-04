//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_shadow_map_creation() {
    let config = ShadowMapConfig::default();
    let shadow_map = ShadowMap::new(config);
    assert_eq!(shadow_map.config().resolution, 1024);
}

#[test]
fn test_shadow_map_orthographic() {
    let mut shadow_map = ShadowMap::new(ShadowMapConfig::default());
    shadow_map.set_orthographic_projection(-10.0, 10.0, -10.0, 10.0, 0.1, 100.0);
    let vp = shadow_map.view_projection_matrix();
    // 检查矩阵元素不是NaN
    assert!(!vp.x_axis.x.is_nan());
    assert!(!vp.y_axis.y.is_nan());
    assert!(!vp.z_axis.z.is_nan());
}

#[test]
fn test_cascaded_shadow_map() {
    let csm = CascadedShadowMap::new(4, 2048);
    assert_eq!(csm.cascade_count(), 4);
    assert_eq!(csm.split_distances().len(), 5);
}

#[test]
fn test_cascaded_split_distances() {
    let csm = CascadedShadowMap::new(4, 1024);
    let distances = csm.split_distances();

    // 验证距离递增
    for i in 0..distances.len() - 1 {
        assert!(distances[i] < distances[i + 1]);
    }
}

#[test]
fn test_cube_shadow_map() {
    let cube_map = CubeShadowMap::new(512, Vec3::ZERO, 10.0);
    assert_eq!(cube_map.far_plane(), 10.0);

    // 验证所有 6 个面都存在
    for i in 0..6 {
        assert!(cube_map.face(i).is_some());
    }
}

#[test]
fn test_cube_shadow_map_update() {
    let mut cube_map = CubeShadowMap::new(512, Vec3::ZERO, 10.0);
    let new_pos = Vec3::new(5.0, 5.0, 5.0);
    cube_map.update_light_position(new_pos);
    assert_eq!(cube_map.light_position(), new_pos);
}
