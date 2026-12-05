//! 已提交场景边界的正交阴影投影；与视图目录和资源分配解耦。
use rcmg_core::Mat4;
use rcmg_game::Vec3;
pub(super) fn shadow_matrix(
    bounds: Option<super::super::bounds::SceneAabb>,
    direction: [f32; 3],
) -> Mat4 {
    let (minimum, maximum) = bounds.map_or(([-5.0; 3], [5.0; 3]), |bounds| {
        (bounds.minimum, bounds.maximum)
    });
    // 先用 f64 求中心/对角线，避免有限大坐标的中间加法或平方溢出。
    let center = core::array::from_fn::<_, 3, _>(|axis| {
        ((f64::from(minimum[axis]) + f64::from(maximum[axis])) * 0.5) as f32
    });
    let center = Vec3::new(center[0], center[1], center[2]);
    let radius = ((0..3)
        .map(|axis| (f64::from(maximum[axis]) - f64::from(minimum[axis])).powi(2))
        .sum::<f64>()
        .sqrt()
        * 0.6)
        .max(5.0) as f32;
    let direction = Vec3::new(direction[0], direction[1], direction[2]).normalize_or_zero();
    let direction = if direction.length_squared() < 0.5 {
        Vec3::new(-0.42, -0.82, -0.36).normalize()
    } else {
        direction
    };
    let eye = center - direction * radius * 2.5;
    let up = if direction.dot(Vec3::Y).abs() > 0.95 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let view = Mat4::look_at_rh(eye, center, up);
    let projection = Mat4::orthographic_rh(-radius, radius, -radius, radius, 0.1, radius * 6.0);
    projection * view
}
