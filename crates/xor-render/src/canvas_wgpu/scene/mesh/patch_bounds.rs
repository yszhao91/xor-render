//! canonical子绘制保守clip门；每view栈上常量，不增加缓存/银行或GPU对象ABI。
use super::SceneMesh;
const IDENTITY: [[f32; 4]; 4] = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];

/// 当前view/light/slice的f64齐次行与六平面；不持资源，不跨帧缓存。
pub(in crate::canvas_wgpu::scene) struct ClipContext {
    rows: [[f64; 4]; 4],
    planes: [[f64; 4]; 6],
    valid: bool,
    restricted: bool,
}
impl ClipContext {
    pub(in crate::canvas_wgpu::scene) fn new(projection: [[f32; 4]; 4]) -> Self {
        let mut rows = [[0.; 4]; 4];
        let mut valid = true;
        for (r, row) in rows.iter_mut().enumerate() {
            for (c, dst) in row.iter_mut().enumerate() {
                let v = projection[c][r];
                valid &= v.is_finite();
                *dst = f64::from(v);
            }
        }
        Self {
            rows,
            planes: planes(rows),
            restricted: false,
            valid,
        }
    }
    /// 只收窄 CPU 支持平面，不改变 GPU 的投影矩阵、深度偏差或 LOD。
    pub(in crate::canvas_wgpu::scene) fn restrict(&mut self, [x0, y0, x1, y1]: [f64; 4]) {
        self.restricted = true;
        for (c, &w) in self.rows[3].iter().enumerate() {
            self.planes[0][c] = self.rows[0][c] - x0 * w;
            self.planes[1][c] = x1 * w - self.rows[0][c];
            self.planes[2][c] = self.rows[1][c] - y0 * w;
            self.planes[3][c] = y1 * w - self.rows[1][c];
        }
    }
    /// 静态地形用子块盒，风动物仅在 LOD 来源含全摆幅包围盒时裁剪，其它保持原路径。
    pub(in crate::canvas_wgpu::scene) fn visible(&self, mesh: &SceneMesh, index: usize) -> bool {
        let batch = &mesh.batches[index];
        if batch.wind_recipe.is_some() && batch.terrain_patch_bounds.is_none() {
            if batch.instances.is_empty() {
                return true;
            }
            return batch.instances.clone().any(|slot| {
                let Some(row) = mesh.lod.sources.get(slot as usize) else {
                    return true;
                };
                if row.levels[3] < 1f32.to_bits() {
                    return true;
                }
                let Some(instance) = mesh.instances.get(slot as usize) else {
                    return true;
                };
                self.intersects(
                    std::array::from_fn(|i| row.local_min[i]),
                    std::array::from_fn(|i| row.local_max[i]),
                    instance.model,
                )
            });
        }
        let Some(local) = batch.terrain_patch_bounds else {
            return true;
        };
        if batch.wind_recipe.is_some() || !self.valid {
            return true;
        }
        for slot in batch.instances.clone() {
            let Some(instance) = mesh.instances.get(slot as usize) else {
                return true;
            };
            if self.intersects(local.minimum, local.maximum, instance.model) {
                return true;
            }
        }
        false
    }
    pub(in crate::canvas_wgpu::scene) fn intersects(
        &self,
        minimum: [f32; 3],
        maximum: [f32; 3],
        model: [[f32; 4]; 4],
    ) -> bool {
        if !self.valid {
            return true;
        }
        let mut extent = [0.; 3];
        for (i, e) in extent.iter_mut().enumerate() {
            if !minimum[i].is_finite() || !maximum[i].is_finite() || minimum[i] > maximum[i] {
                return true;
            }
            *e = f64::from(minimum[i]).abs().max(f64::from(maximum[i]).abs());
        }
        // 常见identity地形不再每patch重算P×M；一般TRS保持完整齐次精度及负scale。
        if model == IDENTITY {
            return support(
                &self.planes,
                minimum,
                maximum,
                error_scale(&self.rows, extent) * 0.00001,
            );
        }
        for column in &model {
            for v in column {
                if !v.is_finite() {
                    return true;
                }
            }
        }
        let mut local = [[0.; 4]; 4];
        let mut cancellation_bound = 0.;
        for (destination, row) in local.iter_mut().zip(&self.rows) {
            for (c, column) in model.iter().enumerate() {
                let a = row[0] * f64::from(column[0]);
                let b = row[1] * f64::from(column[1]);
                let d = row[2] * f64::from(column[2]);
                let e = row[3] * f64::from(column[3]);
                destination[c] = a + b + d + e;
                cancellation_bound +=
                    (a.abs() + b.abs() + d.abs() + e.abs()) * if c == 3 { 1. } else { extent[c] };
            }
        }
        // 绝对运算项上界覆盖旧八角max(sum(abs(clip)))，也覆盖大平移P×M取消误差。
        let epsilon = (1. + cancellation_bound).max(error_scale(&local, extent)) * 0.00001;
        let mut local_planes = planes(local);
        // 收窄后的平面也要作用于含 TRS 的实例。
        if self.restricted {
            for (i, plane) in local_planes[..4].iter_mut().enumerate() {
                for (c, value) in plane.iter_mut().enumerate() {
                    *value = (0..4)
                        .map(|r| self.planes[i][r] * f64::from(model[c][r]))
                        .sum();
                }
            }
        }
        support(&local_planes, minimum, maximum, epsilon)
    }
}
fn planes(rows: [[f64; 4]; 4]) -> [[f64; 4]; 6] {
    let mut result = [[0.; 4]; 6];
    for (c, &w) in rows[3].iter().enumerate() {
        result[0][c] = w + rows[0][c];
        result[1][c] = w - rows[0][c];
        result[2][c] = w + rows[1][c];
        result[3][c] = w - rows[1][c];
        result[4][c] = rows[2][c];
        result[5][c] = w - rows[2][c];
    }
    result
}
fn error_scale(rows: &[[f64; 4]; 4], extent: [f64; 3]) -> f64 {
    let mut bound = 1.;
    for row in rows {
        bound += row[3].abs()
            + row[0].abs() * extent[0]
            + row[1].abs() * extent[1]
            + row[2].abs() * extent[2];
    }
    bound
}
fn support(planes: &[[f64; 4]; 6], minimum: [f32; 3], maximum: [f32; 3], epsilon: f64) -> bool {
    for p in planes {
        let x = f64::from(if p[0] >= 0. { maximum[0] } else { minimum[0] });
        let y = f64::from(if p[1] >= 0. { maximum[1] } else { minimum[1] });
        let z = f64::from(if p[2] >= 0. { maximum[2] } else { minimum[2] });
        if p[3] + p[0] * x + p[1] * y + p[2] * z < -epsilon {
            return false;
        }
    }
    true
}

#[cfg(test)]
pub(in crate::canvas_wgpu::scene) fn visible(
    mesh: &SceneMesh,
    batch: usize,
    projection: Option<[[f32; 4]; 4]>,
) -> bool {
    projection.is_none_or(|p| ClipContext::new(p).visible(mesh, batch))
}
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) fn intersects(
    minimum: [f32; 3],
    maximum: [f32; 3],
    model: [[f32; 4]; 4],
    projection: [[f32; 4]; 4],
) -> bool {
    ClipContext::new(projection).intersects(minimum, maximum, model)
}
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) mod tests;
