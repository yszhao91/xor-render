//! 原始 float 全景的独立双线性函数与精确像素面积积分。
use super::geometry::{panorama_direction, panorama_omega, unit};
use std::f64::consts::PI;

#[derive(Clone)]
pub(in crate::canvas_wgpu::scene::gpu_tests::environment) struct Panorama {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f64; 3]>,
}

impl Panorama {
    pub fn from_float(width: u32, height: u32, rgba: &[[f32; 4]]) -> Self {
        assert_eq!(rgba.len(), width as usize * height as usize);
        Self {
            width,
            height,
            pixels: rgba
                .iter()
                .map(|p| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])])
                .collect(),
        }
    }

    pub fn sample(&self, direction: [f64; 3]) -> [f64; 3] {
        let n = unit(direction);
        let u = 0.5 + n[2].atan2(n[0]) / (2.0 * PI);
        let v = 0.5 - n[1].clamp(-1.0, 1.0).asin() / PI;
        self.sample_uv(u, v)
    }

    pub fn sample_uv(&self, u: f64, v: f64) -> [f64; 3] {
        let px = u.rem_euclid(1.0) * f64::from(self.width) - 0.5;
        let py = v.clamp(0.0, 1.0) * f64::from(self.height) - 0.5;
        let x = px.floor() as i64;
        let y = py.floor() as i64;
        let (fx, fy) = (px - px.floor(), py - py.floor());
        let get = |dx: i64, dy: i64| {
            let ix = (x + dx).rem_euclid(i64::from(self.width)) as usize;
            let iy = (y + dy).clamp(0, i64::from(self.height) - 1) as usize;
            self.pixels[iy * self.width as usize + ix]
        };
        let [a, b, c, d] = [get(0, 0), get(1, 0), get(0, 1), get(1, 1)];
        std::array::from_fn(|i| {
            (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy
        })
    }

    /// 原始像素面积模型和双线性连续模型分别报告，不能混称同一个真值。
    pub fn pixel_energy(&self) -> [f64; 3] {
        let mut result = [0.0; 3];
        for (row, pixels) in self.pixels.chunks_exact(self.width as usize).enumerate() {
            let omega = panorama_omega(row as u32, self.width, self.height);
            for pixel in pixels {
                for i in 0..3 {
                    result[i] += pixel[i] * omega;
                }
            }
        }
        result
    }

    /// 独立原源积分：细分每个全景像素，精确 Ω 子格面积；不读 GPU 源 Cube。
    pub fn integrate(&self, normal: Option<[f64; 3]>, subdivision: u32) -> [f64; 3] {
        assert!(subdivision > 0);
        let mut result = [0.0; 3];
        let width = self.width * subdivision;
        let height = self.height * subdivision;
        for cell_y in 0..self.height {
            for cell_x in 0..self.width {
                // 三乘三原像素全零时，整块双线性函数严格为零；跳过不改变格点积分。
                let active = (-1_i64..=1).any(|dy| {
                    (-1_i64..=1).any(|dx| {
                        let x = (i64::from(cell_x) + dx).rem_euclid(i64::from(self.width)) as usize;
                        let y =
                            (i64::from(cell_y) + dy).clamp(0, i64::from(self.height) - 1) as usize;
                        self.pixels[y * self.width as usize + x]
                            .iter()
                            .any(|v| *v != 0.0)
                    })
                });
                if !active {
                    continue;
                }
                for sub_y in 0..subdivision {
                    let y = cell_y * subdivision + sub_y;
                    let omega = panorama_omega(y, width, height);
                    for sub_x in 0..subdivision {
                        let x = cell_x * subdivision + sub_x;
                        let u = (f64::from(x) + 0.5) / f64::from(width);
                        let v = (f64::from(y) + 0.5) / f64::from(height);
                        let cosine = normal.map_or(1.0, |n| {
                            super::geometry::dot(n, panorama_direction(u, v)).max(0.0) / PI
                        });
                        let sample = self.sample_uv(u, v);
                        for i in 0..3 {
                            result[i] += sample[i] * omega * cosine;
                        }
                    }
                }
            }
        }
        result
    }
}
