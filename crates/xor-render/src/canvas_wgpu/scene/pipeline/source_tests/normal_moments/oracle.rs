//! 独立双精度Jacobian与手写分布黄金；不读取Shader输出或复用其稳定代数。
type V = [f64; 3];
type M = [[f64; 3]; 3];
fn dot(a: V, b: V) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn apply(m: M, v: V) -> V {
    std::array::from_fn(|r| dot(m[r], v))
}
fn transpose(m: M) -> M {
    std::array::from_fn(|i| std::array::from_fn(|j| m[j][i]))
}
fn product(a: M, b: M) -> M {
    let columns = transpose(b);
    std::array::from_fn(|i| std::array::from_fn(|j| dot(a[i], columns[j])))
}
fn outer(a: V, b: V) -> M {
    std::array::from_fn(|i| std::array::from_fn(|j| a[i] * b[j]))
}
fn normalize(v: V) -> V {
    let length = dot(v, v).sqrt();
    v.map(|v| v / length)
}
fn delta_angular(mean: V, second: M, matrix: M) -> f64 {
    let mapped_mean = apply(matrix, mean);
    let length = dot(mapped_mean, mapped_mean).sqrt();
    let unit = normalize(mapped_mean);
    let covariance = {
        let mean_outer = outer(mean, mean);
        std::array::from_fn(|i| std::array::from_fn(|j| second[i][j] - mean_outer[i][j]))
    };
    let jacobian: M = std::array::from_fn(|i| {
        std::array::from_fn(|j| ((if i == j { 1. } else { 0. }) - unit[i] * unit[j]) / length)
    });
    let mapped_covariance = product(product(matrix, covariance), transpose(matrix));
    let angular_covariance = product(product(jacobian, mapped_covariance), transpose(jacobian));
    (0..3).map(|i| angular_covariance[i][i]).sum()
}

#[test]
fn normal_moment_nonorthogonal_signed_scale_delta_goldens_are_independent() {
    // 四个原方向(±a,±a,z)手写原始m/Q；不是重归一的mip伪统计。
    let a = 0.05_f64;
    let z = (1. - 2. * a * a).sqrt();
    let mean = [0., 0., z];
    let second = [[a * a, 0., 0.], [0., a * a, 0.], [0., 0., z * z]];
    for signed_scale in [2., -2.] {
        // B含非正交剪切；旧Mikk列不能偷偷正交化。
        let matrix = [
            [signed_scale, 0.5 * signed_scale, 0.],
            [0., signed_scale, 0.],
            [0., 0., 1.],
        ];
        let expected = 2.25 * signed_scale * signed_scale * a * a / (1. - 2. * a * a);
        assert!((delta_angular(mean, second, matrix) - expected).abs() < 1e-14);
    }
    // Jacobian只在小分散成立：同分布的真正归一二阶不能被冒称严格等于delta值。
    let identity = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let exact = 2. * a * a;
    let approximate = delta_angular(mean, second, identity);
    assert!(approximate > exact);
    assert!((approximate - 2. * a * a / (1. - 2. * a * a)).abs() < 1e-14);
    let rotated_center = normalize([0.1, 0., 1.]);
    let center_bias = 2. * (1. - dot(rotated_center, [0., 0., 1.]));
    assert!((center_bias - (2. - 2. / 1.01_f64.sqrt())).abs() < 1e-14);
}

#[test]
fn normal_moment_constant_and_zero_scale_full_sphere_boundaries_are_explicit() {
    let positive = [[0.6, 0., 0.8], [-0.6, 0., 0.8]];
    let mixed = [[0.6, 0., 0.8], [0.6, 0., -0.8]];
    let apply_zero = |normal: V| {
        if normal[2] < 0. {
            [0., 0., -1.]
        } else {
            [0., 0., 1.]
        }
    };
    assert_eq!(apply_zero(positive[0]), apply_zero(positive[1]));
    assert_ne!(apply_zero(mixed[0]), apply_zero(mixed[1]));
    let mixed_mean: V = std::array::from_fn(|i| (mixed[0][i] + mixed[1][i]) * 0.5);
    assert_eq!(mixed_mean[2], 0.);
    // scale0混合半球有均值相消，须有界回退；全源常量证明才可对任意scale精确0。
    let threshold = 0.2_f64;
    assert_eq!(0.5 * threshold * threshold, 0.020000000000000004);
}

fn half_round_unit(value: f64) -> f64 {
    // 只供独立黄金：直接按binary16 exponent/ulp做RNE，不调用生产codec或f16库。
    if value == 0. {
        return value;
    }
    let exponent = value.abs().log2().floor() as i32;
    let step = 2_f64.powi((exponent - 10).max(-24));
    let position = value.abs() / step;
    let low = position.floor();
    let fraction = position - low;
    let increment = fraction > 0.5 || (fraction == 0.5 && (low as u64 & 1) != 0);
    (low + f64::from(u8::from(increment))) * step * value.signum()
}

#[test]
fn normal_moment_half_component_and_covariance_error_bounds_are_explicit() {
    let delta = 2_f64.powi(-12);
    // exponent=-1区间的两个相邻中点分别验证tie-even向下/向上。
    assert_eq!(half_round_unit(0.75 + delta), 0.75);
    assert_eq!(half_round_unit(0.75 + 3. * delta), 0.75 + 4. * delta);
    for unit in [normalize([0.9, 0.8, 0.4]), normalize([-0.7, 0.2, -0.6])] {
        let second = outer(unit, unit);
        let encoded_mean = unit.map(half_round_unit);
        let mut encoded_second: M =
            std::array::from_fn(|i| std::array::from_fn(|j| half_round_unit(second[i][j])));
        encoded_second[2][2] = 1. - encoded_second[0][0] - encoded_second[1][1];
        assert!((encoded_second[2][2] - second[2][2]).abs() <= 2. * delta);
        let error_outer = outer(encoded_mean, encoded_mean);
        let covariance_error = (0..3)
            .flat_map(|i| (0..3).map(move |j| (i, j)))
            .map(|(i, j)| (encoded_second[i][j] - error_outer[i][j]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(covariance_error <= 10. * delta + 3. * delta * delta);
    }
}
