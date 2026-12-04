//! 透明表面已经需要CPU逐子绘制排序；复用同一迭代，不新增全场景CPU筛选或GPU回读。
use crate::canvas::CanvasVisibilityDistance;

pub(super) fn visible(
    world_center: [f64; 3],
    local_extent: [f64; 3],
    model: &[[f32; 4]; 4],
    eye: [f32; 3],
    policy: CanvasVisibilityDistance,
) -> bool {
    let Some(maximum) = policy.max_distance() else {
        return true;
    };
    let world_extent: [f64; 3] = std::array::from_fn(|axis| {
        (0..3)
            .map(|column| f64::from(model[column][axis]).abs() * local_extent[column])
            .sum()
    });
    if world_center
        .iter()
        .chain(&world_extent)
        .any(|value| !value.is_finite())
        || local_extent
            .iter()
            .chain(&world_extent)
            .any(|value| *value < 0.0)
    {
        return true;
    }
    let nearest: [f64; 3] = std::array::from_fn(|axis| {
        ((f64::from(eye[axis]) - world_center[axis]).abs() - world_extent[axis]).max(0.0)
    });
    let length = |value: [f64; 3]| value.into_iter().map(|x| x * x).sum::<f64>().sqrt();
    // 与GPU同一保守误差尺度；f64仅作有限f32输入的中间运算，非大世界精度承诺。
    let l1 = |value: [f64; 3]| value.into_iter().map(f64::abs).sum::<f64>();
    let epsilon = 0.00001
        * (l1(eye.map(f64::from)) + l1(world_center) + l1(world_extent) + f64::from(maximum) + 1.0);
    length(nearest) <= f64::from(maximum) + epsilon
}
