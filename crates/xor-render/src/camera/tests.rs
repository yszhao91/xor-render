//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::matrix::dot;
use super::*;

#[test]
fn test_camera_perspective_creation() {
    let camera = Camera::perspective(
        [0.0, 0.0, 5.0],
        [0.0, 0.0, 0.0],
        std::f32::consts::FRAC_PI_4,
        16.0 / 9.0,
    );

    assert_eq!(camera.position, [0.0, 0.0, 5.0]);
    assert_eq!(camera.target, [0.0, 0.0, 0.0]);
    assert_eq!(camera.projection_type, ProjectionType::Perspective);
}

#[test]
fn test_camera_orthographic_creation() {
    let camera = Camera::orthographic([0.0, 0.0, 5.0], [0.0, 0.0, 0.0], 20.0, 10.0);

    assert_eq!(camera.position, [0.0, 0.0, 5.0]);
    assert_eq!(camera.target, [0.0, 0.0, 0.0]);
    assert_eq!(camera.projection_type, ProjectionType::Orthographic);
    assert_eq!(camera.orthographic.left, -10.0);
    assert_eq!(camera.orthographic.right, 10.0);
}

#[test]
fn test_camera_set_position() {
    let mut camera = Camera::default();
    camera.set_position([1.0, 2.0, 3.0]);

    assert_eq!(camera.position, [1.0, 2.0, 3.0]);
}

#[test]
fn test_camera_set_target() {
    let mut camera = Camera::default();
    camera.set_target([1.0, 2.0, 3.0]);

    assert_eq!(camera.target, [1.0, 2.0, 3.0]);
}

#[test]
fn test_camera_forward() {
    let camera = Camera::perspective(
        [0.0, 0.0, 5.0],
        [0.0, 0.0, 0.0],
        std::f32::consts::FRAC_PI_4,
        16.0 / 9.0,
    );
    let forward = camera.forward();

    // 前向应该指向 -Z 方向
    assert!((forward[0] - 0.0).abs() < 0.001);
    assert!((forward[1] - 0.0).abs() < 0.001);
    assert!((forward[2] - (-1.0)).abs() < 0.001);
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
fn test_cross_product() {
    let a = [1.0, 0.0, 0.0];
    let b = [0.0, 1.0, 0.0];
    let c = cross(a, b);

    assert_eq!(c, [0.0, 0.0, 1.0]);
}

#[test]
fn test_dot_product() {
    let a = [1.0, 2.0, 3.0];
    let b = [4.0, 5.0, 6.0];
    let result = dot(a, b);

    assert_eq!(result, 32.0); // 1*4 + 2*5 + 3*6 = 32
}

#[test]
fn test_view_matrix() {
    let camera = Camera::perspective(
        [0.0, 0.0, 5.0],
        [0.0, 0.0, 0.0],
        std::f32::consts::FRAC_PI_4,
        16.0 / 9.0,
    );
    let view = camera.view_matrix();

    // 视图矩阵应该是 4x4
    assert_eq!(view.len(), 4);
    assert_eq!(view[0].len(), 4);
}

#[test]
fn test_projection_matrix() {
    let camera = Camera::perspective(
        [0.0, 0.0, 5.0],
        [0.0, 0.0, 0.0],
        std::f32::consts::FRAC_PI_4,
        16.0 / 9.0,
    );
    let proj = camera.projection_matrix();

    // 投影矩阵应该是 4x4
    assert_eq!(proj.len(), 4);
    assert_eq!(proj[0].len(), 4);
}

#[test]
fn test_view_projection_matrix() {
    let camera = Camera::perspective(
        [0.0, 0.0, 5.0],
        [0.0, 0.0, 0.0],
        std::f32::consts::FRAC_PI_4,
        16.0 / 9.0,
    );
    let vp = camera.view_projection_matrix();

    // VP 矩阵应该是 4x4
    assert_eq!(vp.len(), 4);
    assert_eq!(vp[0].len(), 4);
}

#[test]
fn test_camera_default() {
    let camera = Camera::default();

    assert_eq!(camera.position, [0.0, 0.0, 5.0]);
    assert_eq!(camera.target, [0.0, 0.0, 0.0]);
    assert_eq!(camera.projection_type, ProjectionType::Perspective);
}

#[test]
fn test_set_aspect_ratio() {
    let mut camera = Camera::default();
    camera.set_aspect_ratio(4.0 / 3.0);

    assert_eq!(camera.perspective.aspect_ratio, 4.0 / 3.0);
}
