//! 只给实际静态来源的world乘法误差出具保守上界；不更改旧视锥min/max。
use super::geometry::Aabb;
use rcmg_core::Mat4;

pub(super) fn padding(local: Aabb, matrix: Mat4, world: Aabb) -> Option<f32> {
    let inherited = f64::from(local.occlusion_padding?);
    let columns = [
        matrix.x_axis.to_array(),
        matrix.y_axis.to_array(),
        matrix.z_axis.to_array(),
        matrix.w_axis.to_array(),
    ];
    let mut result = 0.0_f64;
    // gamma7包括四次乘法/三次累加；使用EPS而非半EPS包含允许的定向舍入。
    let epsilon = 7.0 * f64::from(f32::EPSILON);
    let gamma = epsilon / (1.0 - epsilon);
    for (axis, (&world_min, &world_max)) in
        world.minimum.iter().zip(&world.maximum).enumerate().take(3)
    {
        let mut lo = f64::from(columns[3][axis]);
        let mut hi = lo;
        let mut magnitude = lo.abs();
        let mut inherited_error = 0.0;
        for (column, values) in columns[..3].iter().enumerate() {
            let factor = f64::from(values[axis]);
            let a = factor * f64::from(local.minimum[column]);
            let b = factor * f64::from(local.maximum[column]);
            lo += a.min(b);
            hi += a.max(b);
            magnitude += a.abs().max(b.abs());
            inherited_error += factor.abs() * inherited;
        }
        let error = gamma * magnitude + inherited_error + 7.0 * f64::from(f32::MIN_POSITIVE);
        result = result
            .max((f64::from(world_min) - (lo - error)).max((hi + error) - f64::from(world_max)));
    }
    let rounded = (result.max(0.0) as f32).next_up().max(f32::MIN_POSITIVE);
    rounded.is_finite().then_some(rounded)
}
