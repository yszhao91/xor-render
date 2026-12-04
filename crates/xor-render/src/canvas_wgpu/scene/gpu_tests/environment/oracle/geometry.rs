//! 从六面局部基与球面积公式推导，不依赖 GPU face switch 的执行。
use std::f64::consts::PI;

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn unit(v: [f64; 3]) -> [f64; 3] {
    let norm = dot(v, v).sqrt();
    assert!(norm.is_finite() && norm > 0.0);
    v.map(|v| v / norm)
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn cross(
    a: [f64; 3],
    b: [f64; 3],
) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn basis(n: [f64; 3]) -> [[f64; 3]; 3] {
    let n = unit(n);
    // 与 kernel 的 Y/Z 分支不同；积分坐标绕 N 的相位不影响连续物理定义。
    let reference = if n[2].abs() < 0.95 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let tangent = unit(cross(reference, n));
    [tangent, cross(n, tangent), n]
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn local_to_world(
    basis: [[f64; 3]; 3],
    v: [f64; 3],
) -> [f64; 3] {
    std::array::from_fn(|axis| (0..3).map(|i| basis[i][axis] * v[i]).sum())
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn cube_direction(
    face: u32,
    u: f64,
    v: f64,
) -> [f64; 3] {
    const AXES: [[[f64; 3]; 3]; 6] = [
        [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]],
        [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]],
        [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]],
        [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]],
        [[0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]],
    ];
    let [normal, right, down] = AXES[face as usize];
    unit(std::array::from_fn(|i| {
        normal[i] + (2.0 * u - 1.0) * right[i] + (2.0 * v - 1.0) * down[i]
    }))
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn cube_omega(
    x: u32,
    y: u32,
    size: u32,
) -> f64 {
    let edge = |pixel: u32| 2.0 * f64::from(pixel) / f64::from(size) - 1.0;
    let integral = |s: f64, t: f64| (s * t).atan2((1.0 + s * s + t * t).sqrt());
    let (s0, s1, t0, t1) = (edge(x), edge(x + 1), edge(y), edge(y + 1));
    integral(s1, t1) + integral(s0, t0) - integral(s1, t0) - integral(s0, t1)
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn panorama_direction(
    u: f64,
    v: f64,
) -> [f64; 3] {
    let longitude = (u - 0.5) * 2.0 * PI;
    let latitude = (0.5 - v) * PI;
    [
        latitude.cos() * longitude.cos(),
        latitude.sin(),
        latitude.cos() * longitude.sin(),
    ]
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn panorama_omega(
    row: u32,
    width: u32,
    height: u32,
) -> f64 {
    let theta_top = PI * f64::from(row) / f64::from(height);
    let theta_bottom = PI * f64::from(row + 1) / f64::from(height);
    2.0 * PI / f64::from(width) * (theta_top.cos() - theta_bottom.cos())
}
