//! 将资产尺寸和局部格网范围映射到 RCMG 的同格网土方合同。
use super::{HeightfieldPayload, payload::invalid};
use rcmg_mesh::measurement::{EarthworkGrid, HeightfieldEarthwork, MeshMeasureOptions};
use xor_base::XorResult;

impl HeightfieldPayload {
    /// 比较同一局部格网中的现状与设计高程。size_m 为整幅地形的 X、Z 跨距
    /// 及 Y 高度倍率，按 [X, Y, Z] 传入。bounds 为含端点的格点
    /// [xmin, zmin, xmax, zmax]，必须至少围出一个单元且完全落在源内。
    /// 两份来源须同分辨率、同位置，调用方负责配准和实体世界缩放。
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
        let grid = EarthworkGrid::Uniform {
            samples: [self.width() as usize, self.height() as usize],
            span_m: [size_m[0].into(), size_m[2].into()],
        };
        // 资产载荷已有格点容量限制，不能用测量工具的默认上限截断合法大图。
        let points = self.heights().len();
        let options = MeshMeasureOptions {
            maximum_vertices: points,
            maximum_triangles: points.saturating_mul(2),
            maximum_work: points,
            ..Default::default()
        };
        grid.measure(
            self.heights(),
            design.heights(),
            size_m[1].into(),
            bounds.map(|v| v as usize),
            options,
        )
        .map_err(|e| invalid(&e.to_string()))
    }
}

#[cfg(test)]
mod tests;
