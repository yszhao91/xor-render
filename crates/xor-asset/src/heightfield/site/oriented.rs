//! 局部米制旋转足迹仅在与细三角正面积相交的区域内测量。
use super::{Extrema, HeightfieldPayload, HeightfieldSiteProfile, invalid, triangle_rises};
use rcmg_geometry::{ConvexBoxClass, ConvexClipError, ConvexClipRegion};
use xor_base::XorResult;

type Point = [f64; 2];

impl HeightfieldPayload {
    /// 在局部 XZ 米制平面测量有朝向的矩形场坪。center_xz_m 是中心，
    /// extent_m 是完整宽、深，角度从 +X 朝 +Z 为正。size_m 沿用 site_profile。
    /// 四角须全部落在本地形内；只共边/点的邻面排除。高程取裁剪顶点，
    /// 最陡坡取所有正面积交叠面。以给定 f64 角点为几何输入，交点使用 f64 近似。
    /// 工作量与旋转矩形外包框覆盖的格元数成正比，辅助空间恒定。
    pub fn oriented_site_profile(
        &self,
        size_m: [f32; 3],
        center_xz_m: Point,
        extent_m: Point,
        angle_degrees: f64,
    ) -> XorResult<HeightfieldSiteProfile> {
        self.validate_surface_region(size_m, [0, 0, self.width() - 1, self.height() - 1])?;
        if center_xz_m.iter().any(|v| !v.is_finite())
            || extent_m.iter().any(|v| !v.is_finite() || *v <= 0.)
            || !angle_degrees.is_finite()
        {
            return Err(invalid("场址中心、方位角须有限，宽深须为有限正米数"));
        }
        let (s, c) = direction(angle_degrees);
        let [hw, hd] = extent_m.map(|v| 0.5 * v);
        let [cx, cz] = center_xz_m;
        let corners = [[-hw, -hd], [hw, -hd], [hw, hd], [-hw, hd]]
            .map(|[u, v]| [cx + (u * c - v * s), cz + (u * s + v * c)]);
        let sx = f64::from(size_m[0]);
        let sz = f64::from(size_m[2]);
        if corners.iter().any(|[x, z]| {
            !x.is_finite() || !z.is_finite() || x.abs() > sx * 0.5 || z.abs() > sz * 0.5
        }) {
            return Err(invalid("旋转场址越出地形范围"));
        }
        let [xmin, xmax] = candidate_cells(&corners, 0, sx, self.width() - 1);
        let [zmin, zmax] = candidate_cells(&corners, 1, sz, self.height() - 1);
        let region = ConvexClipRegion::new(&corners).map_err(clip_error)?;
        let mut result = Extrema::new();
        for z in zmin..zmax {
            let z0 = coordinate(z, self.height() - 1, sz);
            let z1 = coordinate(z + 1, self.height() - 1, sz);
            for x in xmin..xmax {
                let x0 = coordinate(x, self.width() - 1, sx);
                let x1 = coordinate(x + 1, self.width() - 1, sx);
                let class = region
                    .classify_box([x0, z0], [x1, z1])
                    .map_err(clip_error)?;
                if class == ConvexBoxClass::Outside {
                    continue;
                }
                let heights = self.cell_heights_m(x, z, size_m[1]);
                if class == ConvexBoxClass::Inside {
                    result.full_cell(self, size_m, [x, z], heights);
                    continue;
                }
                let b = [x1, z0];
                let c = [x0, z1];
                for (second, tri) in [(false, [[x0, z0], b, c]), (true, [[x1, z1], c, b])] {
                    let clipped = region.intersection_vertices(&tri).map_err(clip_error)?;
                    if clipped.is_empty() {
                        continue;
                    }
                    let rises = triangle_rises(heights, second);
                    result.gradient([x, z], self.metric_gradient(size_m, rises));
                    let base = if second { heights[3] } else { heights[0] };
                    for [px, pz] in clipped {
                        let height = if [px, pz] == tri[0] {
                            base
                        } else if [px, pz] == b {
                            heights[1]
                        } else if [px, pz] == c {
                            heights[2]
                        } else {
                            let fx = (px - tri[0][0]) / (x1 - x0);
                            let fz = (pz - tri[0][1]) / (z1 - z0);
                            base + rises[0] * fx + rises[1] * fz
                        };
                        result.height(height);
                    }
                }
            }
        }
        result.finish()
    }
}

fn clip_error(error: ConvexClipError) -> xor_base::XorError {
    invalid(&format!("场址裁剪无法确认: {error:?}"))
}

fn direction(degrees: f64) -> (f64, f64) {
    // 整四分之一圈直接取基向量，避免本应重合的格边因近似 cos(90°) 越界。
    match degrees.rem_euclid(360.) {
        0. => (0., 1.),
        90. => (1., 0.),
        180. => (0., -1.),
        270. => (-1., 0.),
        other => other.to_radians().sin_cos(),
    }
}

fn coordinate(index: u32, cells: u32, span: f64) -> f64 {
    (f64::from(index) / f64::from(cells) - 0.5) * span
}

fn candidate_cells(points: &[Point; 4], axis: usize, span: f64, cells: u32) -> [u32; 2] {
    let to_index = |p: Point| (p[axis] / span + 0.5) * f64::from(cells);
    let low = points
        .iter()
        .copied()
        .map(to_index)
        .fold(f64::INFINITY, f64::min);
    let high = points
        .iter()
        .copied()
        .map(to_index)
        .fold(f64::NEG_INFINITY, f64::max);
    // 多查一圈吸收外包索引的舍入误差。足迹先严格验域，未截短任何输入。
    [
        (low.floor() as u32).saturating_sub(1),
        (high.ceil() as u32).saturating_add(1).min(cells),
    ]
}

#[cfg(test)]
mod tests;
