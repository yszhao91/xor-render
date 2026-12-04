//! 以高度源的 fine 三角面为准，在局部 XZ 平面上分别积分挖方和填方。
use super::{HeightfieldPayload, payload::invalid};
use xor_base::XorResult;

/// 原地几何体积；土壤松胀、压实和运输损耗由施工调用方另行处理。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct HeightfieldEarthwork {
    /// 现状高于设计面的体积，立方米。
    pub cut_m3: f64,
    /// 设计高于现状面的体积，立方米。
    pub fill_m3: f64,
}

impl HeightfieldPayload {
    /// 比较同一局部格网中的现状与设计高程。size_m 为整幅地形的 X、Z 跨距
    /// 及 Y 高度倍率，按 [X, Y, Z] 传入。bounds 为含端点的格点
    /// [xmin, zmin, xmax, zmax]，必须至少围出一个单元且完全落在源内。
    /// 两份来源须同分辨率、同位置；调用方负责配准和实体世界缩放。
    /// 仅扫描所选格元，辅助空间为常量。尺寸、分辨率或范围无效时返回错误。
    pub fn earthwork(
        &self,
        design: &Self,
        size_m: [f32; 3],
        bounds: [u32; 4],
    ) -> XorResult<HeightfieldEarthwork> {
        if self.width() != design.width() || self.height() != design.height() {
            return Err(invalid("土方比较要求现状与设计格网分辨率相同"));
        }
        self.validate_surface_region(size_m, bounds)?;
        let [xmin, zmin, xmax, zmax] = bounds;
        let dx = f64::from(size_m[0]) / f64::from(self.width() - 1);
        let dz = f64::from(size_m[2]) / f64::from(self.height() - 1);
        let triangle_area = dx * dz * 0.5;
        let width = self.width() as usize;
        let difference = |i: usize| {
            (f64::from(design.heights()[i]) - f64::from(self.heights()[i])) * f64::from(size_m[1])
        };
        let mut quantity = HeightfieldEarthwork::default();
        for z in zmin..zmax {
            for x in xmin..xmax {
                let i = z as usize * width + x as usize;
                let [a, b, c, d] = [i, i + 1, i + width, i + width + 1].map(difference);
                // 与 surface_sample 的细三角对角线一致。高差异号时，零线把同片内的挖填分开。
                for mut heights in [[a, b, c], [d, c, b]] {
                    heights.sort_unstable_by(f64::total_cmp);
                    let [low, mid, high] = heights;
                    quantity.fill_m3 += triangle_area * positive_mean(low, mid, high);
                    quantity.cut_m3 += triangle_area * positive_mean(-high, -mid, -low);
                }
            }
        }
        Ok(quantity)
    }
}

/// 已排序三顶点线性高差正部在整个三角形上的平均值，零线交点按边长比例求得。
fn positive_mean(low: f64, mid: f64, high: f64) -> f64 {
    if high <= 0.0 {
        return 0.0;
    }
    if low >= 0.0 {
        return (low + mid + high) / 3.0;
    }
    if mid <= 0.0 {
        // 一个正顶点：小三角面积比例为两条邻边截取比例之积。
        return high / 3.0 * (high / (high - low)) * (high / (high - mid));
    }
    // 两个正顶点：将正四边形分成两个三角形分别积分，避免由带符号净量反推微小填方。
    let first_area_ratio = high / (high - low);
    let second_area_ratio = (mid / (mid - low)) * (-low / (high - low));
    (first_area_ratio * (mid + high) + second_area_ratio * mid) / 3.0
}

#[cfg(test)]
mod tests;
