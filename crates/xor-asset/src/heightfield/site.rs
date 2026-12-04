//! 对格点对齐的矩形足迹检查完整 fine 表面，供选址和高程净空比较。
use super::{HeightfieldPayload, payload::invalid, surface::triangle_rises};
use xor_base::XorResult;

mod oriented;

/// 全部格元的局部物理高程包络和最陡三角面。竖直方向为地形局部 +Y。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeightfieldSiteProfile {
    /// 足迹内最低高程（米）。
    pub min_height_m: f64,
    /// 足迹内最高高程（米）；水平底板标高减此值即最小竖直净空。
    pub max_height_m: f64,
    /// 全部三角面相对水平面的最大坡角（度）。
    pub max_slope_degrees: f64,
    /// 最陡面所属格元左下格点 [x, z]；并列按 z、x 升序保留第一处。
    pub steepest_cell: [u32; 2],
}

impl HeightfieldSiteProfile {
    /// 足迹内最高点与最低点的垂直距离（米）。
    pub fn relief_m(&self) -> f64 {
        self.max_height_m - self.min_height_m
    }

    /// 两项均在限值内（含等号）返回 true。坡限须为 0..=90 度，高差限须有限非负。
    pub fn accepts(&self, max_slope_degrees: f64, max_relief_m: f64) -> XorResult<bool> {
        if !(0.0..=90.0).contains(&max_slope_degrees)
            || !max_relief_m.is_finite()
            || max_relief_m < 0.0
        {
            return Err(invalid(
                "场址坡度上限须为 0 到 90 度，高差上限须为有限非负米数",
            ));
        }
        Ok(self.max_slope_degrees <= max_slope_degrees && self.relief_m() <= max_relief_m)
    }
}

impl HeightfieldPayload {
    /// 对同一地形局部坐标下的闭矩形 [xmin,zmin,xmax,zmax] 求高程和坡度极值。
    /// bounds 为含端点的格点，须在源内且至少包含一个格元。size_m 为整幅地形的
    /// [X 跨距, Y 高度倍率, Z 跨距]（米）。恰好检查 2 × 格元数个三角面，辅助空间恒定。
    /// 输入无效返回错误；实体变换和跨地形拼接由调用者在物理坐标边界处理。
    pub fn site_profile(
        &self,
        size_m: [f32; 3],
        bounds: [u32; 4],
    ) -> XorResult<HeightfieldSiteProfile> {
        self.validate_surface_region(size_m, bounds)?;
        let [xmin, zmin, xmax, zmax] = bounds;
        let mut result = Extrema::new();
        for z in zmin..zmax {
            for x in xmin..xmax {
                let heights = self.cell_heights_m(x, z, size_m[1]);
                result.full_cell(self, size_m, [x, z], heights);
            }
        }
        result.finish()
    }
}

struct Extrema {
    low: f64,
    high: f64,
    max_gradient_squared: f64,
    steepest_cell: [u32; 2],
}

impl Extrema {
    fn full_cell(
        &mut self,
        source: &HeightfieldPayload,
        size: [f32; 3],
        cell: [u32; 2],
        heights: [f64; 4],
    ) {
        // 每片上的高程是仿射函数，极值必在顶点；两片法向可不同，均要检查。
        for h in heights {
            self.height(h);
        }
        for second in [false, true] {
            self.gradient(
                cell,
                source.metric_gradient(size, triangle_rises(heights, second)),
            );
        }
    }
    fn new() -> Self {
        Self {
            low: f64::INFINITY,
            high: f64::NEG_INFINITY,
            max_gradient_squared: -1.0,
            steepest_cell: [0; 2],
        }
    }
    fn height(&mut self, height: f64) {
        self.low = self.low.min(height);
        self.high = self.high.max(height);
    }
    fn gradient(&mut self, cell: [u32; 2], [gx, gz]: [f64; 2]) {
        let squared = gx * gx + gz * gz;
        if squared > self.max_gradient_squared {
            self.max_gradient_squared = squared;
            self.steepest_cell = cell;
        }
    }
    fn finish(self) -> XorResult<HeightfieldSiteProfile> {
        if !self.low.is_finite() {
            return Err(invalid("场址没有可表示的正面积覆盖"));
        }
        Ok(HeightfieldSiteProfile {
            min_height_m: self.low,
            max_height_m: self.high,
            max_slope_degrees: self.max_gradient_squared.sqrt().atan().to_degrees(),
            steepest_cell: self.steepest_cell,
        })
    }
}

#[cfg(test)]
mod tests;
