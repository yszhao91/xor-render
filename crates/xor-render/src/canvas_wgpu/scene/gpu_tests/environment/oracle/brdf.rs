//! 独立微表面积分：从 GGX 分布、Smith Lambda 与反射 Jacobian 求积。
//! 张量格点是确定二维求积，既不调用也不重写 GPU Hammersley 序列。
use super::geometry::{basis, dot, local_to_world};
use super::integration::Grid;
use std::f64::consts::PI;

fn lambda(cosine: f64, alpha_squared: f64) -> f64 {
    ((1.0 + alpha_squared * (cosine.recip().powi(2) - 1.0)).sqrt() - 1.0) * 0.5
}

fn azimuths(count: u32) -> Vec<[f64; 2]> {
    (0..count)
        .map(|i| {
            let phi = 2.0 * PI * (f64::from(i) + 0.5) / f64::from(count);
            [phi.cos(), phi.sin()]
        })
        .collect()
}

fn half_vectors(roughness: f64, grid: Grid) -> Vec<[f64; 3]> {
    let alpha_squared = roughness.powi(4);
    (0..grid.polar)
        .map(|i| {
            let t = (f64::from(i) + 0.5) / f64::from(grid.polar);
            let tail = t.powi(4);
            // u=1-t⁴，du=-4t³dt；细化GGX远源尾部，避免均匀u两阶同时漏亮斑。
            // 直接保留tail作分母，不用1-u再减回去而丢失浮点精度。
            let cosine = (1.0 + alpha_squared * (1.0 - tail) / tail).sqrt().recip();
            [(1.0 - cosine * cosine).sqrt(), cosine, 4.0 * t.powi(3)]
        })
        .collect()
}

/// 按 roughness 行预计算相同 half-vector 几何；全行 128 个 NoV 都独立求积。
pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn dfg_row(
    roughness: f64,
    columns: u32,
    grid: Grid,
) -> Vec<[f64; 2]> {
    let angles = azimuths(grid.azimuth);
    let halves = half_vectors(roughness, grid);
    (0..columns)
        .map(|column| {
            let nv = (f64::from(column) + 0.5) / f64::from(columns);
            dfg_integral(nv, roughness, &halves, &angles, grid)
        })
        .collect()
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn dfg_at(
    nv: f64,
    roughness: f64,
    grid: Grid,
) -> [f64; 2] {
    assert!(nv > 0.0 && nv <= 1.0 && roughness > 0.0 && roughness <= 1.0);
    dfg_integral(
        nv,
        roughness,
        &half_vectors(roughness, grid),
        &azimuths(grid.azimuth),
        grid,
    )
}

fn dfg_integral(
    nv: f64,
    roughness: f64,
    halves: &[[f64; 3]],
    angles: &[[f64; 2]],
    grid: Grid,
) -> [f64; 2] {
    let a2 = roughness.powi(4);
    let vx = (1.0 - nv * nv).sqrt();
    let lv = lambda(nv, a2);
    let mut result = [0.0; 2];
    for [sin_h, nh, jacobian] in halves {
        for [cos_phi, _] in angles {
            let vh = vx * sin_h * cos_phi + nv * nh;
            let nl = 2.0 * vh * nh - nv;
            if vh <= 0.0 || nl <= 0.0 {
                continue;
            }
            let g2 = (1.0 + lv + lambda(nl, a2)).recip();
            // f*NoL*dOmega_L / (D*NoH*dOmega_H), dOmega_L=4*VoH*dOmega_H。
            let response = g2 * vh / (nv * nh) * jacobian;
            let fc = (1.0 - vh.clamp(0.0, 1.0)).powi(5);
            result[0] += (1.0 - fc) * response;
            result[1] += fc * response;
        }
    }
    result.map(|value| value / grid.directions() as f64)
}

/// N=V 预滤波近似与完整 BRDF 是两项独立结果，不把近似误差藏在容差里。
pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn prefilter(
    source: impl Fn([f64; 3]) -> [f64; 3],
    normal: [f64; 3],
    roughness: f64,
    grid: Grid,
) -> [f64; 3] {
    let frame = basis(normal);
    let mut sum = [0.0; 3];
    let mut weights = 0.0;
    let angles = azimuths(grid.azimuth);
    for [sin_h, nh, jacobian] in half_vectors(roughness, grid) {
        let nl = 2.0 * nh * nh - 1.0;
        if nl <= 0.0 {
            continue;
        }
        for [cos_phi, sin_phi] in &angles {
            let direction = local_to_world(
                frame,
                [2.0 * nh * sin_h * cos_phi, 2.0 * nh * sin_h * sin_phi, nl],
            );
            let sample = source(direction);
            for i in 0..3 {
                sum[i] += sample[i] * nl * jacobian;
            }
            weights += nl * jacobian;
        }
    }
    assert!(weights > 0.0);
    sum.map(|v| v / weights)
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn full_specular(
    source: impl Fn([f64; 3]) -> [f64; 3],
    normal: [f64; 3],
    view: [f64; 3],
    roughness: f64,
    f0: [f64; 3],
    grid: Grid,
) -> [f64; 3] {
    let frame = basis(normal);
    let nv = dot(normal, view);
    if nv <= 0.0 {
        return [0.0; 3];
    }
    let a2 = roughness.powi(4);
    let mut sum = [0.0; 3];
    let angles = azimuths(grid.azimuth);
    for [sin_h, nh, jacobian] in half_vectors(roughness, grid) {
        for [cos_phi, sin_phi] in &angles {
            let h = local_to_world(frame, [sin_h * cos_phi, sin_h * sin_phi, nh]);
            let vh = dot(view, h);
            let l = std::array::from_fn(|i| 2.0 * vh * h[i] - view[i]);
            let nl = dot(normal, l);
            if vh <= 0.0 || nl <= 0.0 {
                continue;
            }
            let g2 = (1.0 + lambda(nv, a2) + lambda(nl, a2)).recip();
            let sample = source(l);
            let fc = (1.0 - vh.clamp(0.0, 1.0)).powi(5);
            for i in 0..3 {
                sum[i] += sample[i] * (f0[i] + (1.0 - f0[i]) * fc) * g2 * vh / (nv * nh) * jacobian;
            }
        }
    }
    sum.map(|v| v / grid.directions() as f64)
}
