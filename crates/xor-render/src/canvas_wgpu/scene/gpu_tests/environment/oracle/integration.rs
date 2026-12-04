//! 规则二维中点格点；以面积度量积分，不调用 GPU 的低差异序列。
use super::geometry::{basis, local_to_world};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub(in crate::canvas_wgpu::scene::gpu_tests::environment) struct Grid {
    pub polar: u32,
    pub azimuth: u32,
}

impl Grid {
    pub const COARSE: Self = Self {
        polar: 256,
        azimuth: 256,
    };
    pub const FINE: Self = Self {
        polar: 512,
        azimuth: 256,
    };
    pub fn directions(self) -> u64 {
        u64::from(self.polar) * u64::from(self.azimuth)
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn sphere(
    source: impl Fn([f64; 3]) -> [f64; 3],
    grid: Grid,
) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for y in 0..grid.polar {
        let z = 1.0 - 2.0 * (f64::from(y) + 0.5) / f64::from(grid.polar);
        let radius = (1.0 - z * z).sqrt();
        for x in 0..grid.azimuth {
            let phi = 2.0 * PI * (f64::from(x) + 0.5) / f64::from(grid.azimuth);
            let sample = source([radius * phi.cos(), radius * phi.sin(), z]);
            for i in 0..3 {
                sum[i] += sample[i];
            }
        }
    }
    sum.map(|v| v * (4.0 * PI) / grid.directions() as f64)
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn diffuse(
    source: impl Fn([f64; 3]) -> [f64; 3],
    normal: [f64; 3],
    grid: Grid,
) -> [f64; 3] {
    let frame = basis(normal);
    let mut sum = [0.0; 3];
    for y in 0..grid.polar {
        let cosine = (f64::from(y) + 0.5) / f64::from(grid.polar);
        let sine = (1.0 - cosine * cosine).sqrt();
        for x in 0..grid.azimuth {
            let phi = 2.0 * PI * (f64::from(x) + 0.5) / f64::from(grid.azimuth);
            let direction = local_to_world(frame, [sine * phi.cos(), sine * phi.sin(), cosine]);
            let sample = source(direction);
            for i in 0..3 {
                sum[i] += sample[i] * 2.0 * cosine;
            }
        }
    }
    sum.map(|v| v / grid.directions() as f64)
}
