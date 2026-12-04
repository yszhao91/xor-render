//! 小规模交互向量运算。
pub(super) fn distance(left: [f32; 3], right: [f32; 3]) -> f32 {
    let delta = [left[0] - right[0], left[1] - right[1], left[2] - right[2]];
    (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt()
}

pub(super) fn subtract(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}
