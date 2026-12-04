//! 精确二进制解析例核验度量选择，不把普通f64长链称全域数学oracle。
// 以下整数/二分幂运算在f64中精确；GPU数值基本运算仍必须实际专项回读。

#[test]
fn off_axis_depth_displacement_cannot_use_only_error_over_depth() {
    // 原点(32,8)，扰动(0,-1)，误差1；两点包含在xmax32/zmin7的并集中。
    let actual = 32.0_f64 / 7.0 - 32.0 / 8.0;
    let naive = 1.0 / 7.0;
    let bound = 1.0 * (7.0 + 32.0) / (7.0 * 7.0);
    assert!(actual > naive);
    assert!(actual < bound);
    // 非精确7的除法仅为明确解析反例数值展示；不拿此值定义GPU误差容差。
}

#[test]
fn orthographic_size_and_viewport_error_reference_are_exact_binary_values() {
    let world_error = 0.125_f64 * 4.0; // 非均匀scale最大轴4
    let vertical_projection = 0.25; // 正交verticalSize8
    let half_viewport = 256.0;
    assert_eq!(world_error * vertical_projection * half_viewport, 32.0);
    assert_eq!(world_error * vertical_projection * 128.0, 16.0);
}

#[test]
fn matrix_norm_max_bounds_mirrored_nonuniform_scale_without_square_root() {
    // 对角[-8,2,0.5]的1范数和∞范数都为8，镜像不改变误差上界。
    let diagonal = [-8.0_f64, 2.0, 0.5];
    let upper = diagonal.into_iter().map(f64::abs).fold(0.0, f64::max);
    assert_eq!(upper, 8.0);
    for direction in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
        let squared: f64 = direction
            .iter()
            .zip(diagonal)
            .map(|(axis, scale)| (axis * scale).powi(2))
            .sum();
        assert!(squared <= upper * upper);
    }
}
