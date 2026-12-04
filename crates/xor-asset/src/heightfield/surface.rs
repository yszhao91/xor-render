//! 规范高度源的只读 fine 三角表面查询；不复制数据，不把超界查询夹到边缘。
use super::HeightfieldPayload;
use xor_base::{XorError, XorResult};

/// 按 fine 索引的对角线返回所选三角形沿正 X、Z 跨一格的高度增量。
pub(super) fn triangle_rises([a, b, c, d]: [f64; 4], second: bool) -> [f64; 2] {
    if second {
        [d - c, d - b]
    } else {
        [b - a, c - a]
    }
}

/// 局部高度与真实细分三角面的几何法线；不是平滑着色法线或粗 LOD 高度。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeightfieldSurfaceSample {
    pub height: f32,
    pub geometric_normal: [f32; 3],
    pub uv: [f32; 2],
}

impl HeightfieldPayload {
    pub(super) fn cell_heights_m(&self, x: u32, z: u32, height_scale_m: f32) -> [f64; 4] {
        let width = self.width() as usize;
        let i = z as usize * width + x as usize;
        [i, i + 1, i + width, i + width + 1]
            .map(|index| f64::from(self.heights()[index]) * f64::from(height_scale_m))
    }

    /// 点采样和区域资格共用同一细三角梯度，两个水平轴分别依实际物理间距换算。
    pub(super) fn metric_gradient(&self, size: [f32; 3], [sx, sz]: [f64; 2]) -> [f64; 2] {
        [
            sx * f64::from(self.width() - 1) / f64::from(size[0]),
            sz * f64::from(self.height() - 1) / f64::from(size[2]),
        ]
    }

    pub(super) fn validate_surface_region(
        &self,
        size: [f32; 3],
        bounds: [u32; 4],
    ) -> XorResult<()> {
        if size.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err(XorError::message("地形尺寸须为有限正米数"));
        }
        let [xmin, zmin, xmax, zmax] = bounds;
        if xmin >= xmax || zmin >= zmax || xmax >= self.width() || zmax >= self.height() {
            return Err(XorError::message("地形范围须在格网内且包含完整格元"));
        }
        Ok(())
    }
    /// 沿生产渲染合同：中心位于 XZ 原点，高度源乘 size.y；支持有符号高度。
    /// 对角线为 (x+1,z) 到 (x,z+1)，与生产地形 fine 索引相同。
    pub fn surface_sample(
        &self,
        size: [f32; 3],
        xz: [f32; 2],
    ) -> XorResult<Option<HeightfieldSurfaceSample>> {
        if size.iter().any(|v| !v.is_finite() || *v <= 0.0) || xz.iter().any(|v| !v.is_finite()) {
            return Err(XorError::message("地形查询尺寸/坐标必须有限，尺寸须为正"));
        }
        let uv = [
            f64::from(xz[0]) / f64::from(size[0]) + 0.5,
            f64::from(xz[1]) / f64::from(size[2]) + 0.5,
        ];
        if uv.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return Ok(None);
        }
        let gx = uv[0] * f64::from(self.width() - 1);
        let gz = uv[1] * f64::from(self.height() - 1);
        let x = (gx.floor() as u32).min(self.width() - 2);
        let z = (gz.floor() as u32).min(self.height() - 2);
        let fx = gx - f64::from(x);
        let fz = gz - f64::from(z);
        let heights = self.cell_heights_m(x, z, size[1]);
        let second = fx + fz > 1.0;
        let [sx, sz] = triangle_rises(heights, second);
        let height = if second {
            let [_, b, c, d] = heights;
            d + (c - d) * (1.0 - fx) + (b - d) * (1.0 - fz)
        } else {
            heights[0] + sx * fx + sz * fz
        };
        let [gx, gz] = self.metric_gradient(size, [sx, sz]);
        let normal = [-gx, 1.0, -gz];
        let maximum = normal.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        let scaled = normal.map(|v| v / maximum);
        let length = scaled.iter().map(|v| v * v).sum::<f64>().sqrt();
        let height = height as f32;
        if !height.is_finite() {
            return Err(XorError::message("地形查询高度超过 f32 表示范围"));
        }
        Ok(Some(HeightfieldSurfaceSample {
            height,
            geometric_normal: scaled.map(|v| (v / length) as f32),
            uv: uv.map(|v| v as f32),
        }))
    }
}

#[cfg(test)]
#[path = "surface/tests.rs"]
mod tests;
