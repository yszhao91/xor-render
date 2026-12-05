//! CSM借同次P/VP的眼深度切片；pose-free角点只决定尺寸，世界角点决定位置。
use super::{invalid, ViewCamera};
use crate::canvas_wgpu::CanvasRenderError;
use rcmg_core::Mat4;

#[derive(Clone, Copy, Debug)]
pub(in crate::canvas_wgpu) struct FrustumSlice {
    pub(in crate::canvas_wgpu) view_corners: [[f64; 3]; 8],
    pub(in crate::canvas_wgpu) world_corners: [[f64; 3]; 8],
}

impl ViewCamera {
    /// 角点次序TL/TR/BL/BR，前四near后四far；不按clip后aspect重建P。
    pub(in crate::canvas_wgpu) fn frustum_slice(
        self,
        near: f32,
        far: f32,
    ) -> Result<FrustumSlice, CanvasRenderError> {
        let (_, _, range) = self.light_depth_camera();
        if !near.is_finite() || !far.is_finite() || near < range[0] || far > range[1] || near >= far
        {
            return Err(invalid("", "级联切片必须处于实际相机近远范围且严格递增"));
        }
        let mut result = FrustumSlice {
            view_corners: [[0.0; 3]; 8],
            world_corners: [[0.0; 3]; 8],
        };
        for (corner, xy) in [[-1.0, 1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]]
            .into_iter()
            .enumerate()
        {
            // 相机Reverse-Z的1为作者near、0为far；级联切分仍是递增正眼深度。
            let view = [
                point(self.inverse_projection, xy, 1.0)?,
                point(self.inverse_projection, xy, 0.0)?,
            ];
            let world = [
                point(self.inverse_view_projection, xy, 1.0)?,
                point(self.inverse_view_projection, xy, 0.0)?,
            ];
            let span = view[0][2] - view[1][2];
            if !span.is_finite() || span <= 0.0 {
                return Err(invalid("", "实际P的眼深度射线必须有限且递增"));
            }
            for (plane, depth) in [near, far].into_iter().enumerate() {
                let t = (f64::from(depth) + view[0][2]) / span;
                let index = plane * 4 + corner;
                result.view_corners[index] = interpolate(view, t)?;
                result.world_corners[index] = interpolate(world, t)?;
            }
        }
        Ok(result)
    }
}

fn point(matrix: Mat4, [x, y]: [f64; 2], z: f64) -> Result<[f64; 3], CanvasRenderError> {
    let columns = [matrix.x_axis, matrix.y_axis, matrix.z_axis, matrix.w_axis]
        .map(|v| v.to_array().map(f64::from));
    let vector = [x, y, z, 1.0];
    let result = std::array::from_fn::<_, 4, _>(|row| {
        (0..4)
            .map(|col| columns[col][row] * vector[col])
            .sum::<f64>()
    });
    if result[3] == 0.0 || !result.into_iter().all(f64::is_finite) {
        return Err(invalid("", "实际逆投影角点必须有限且齐次坐标非零"));
    }
    let point = std::array::from_fn(|axis| result[axis] / result[3]);
    if !point.into_iter().all(f64::is_finite) {
        return Err(invalid("", "实际逆投影除齐次坐标后必须有限"));
    }
    Ok(point)
}

fn interpolate(points: [[f64; 3]; 2], t: f64) -> Result<[f64; 3], CanvasRenderError> {
    let result =
        std::array::from_fn(|axis| points[0][axis] + (points[1][axis] - points[0][axis]) * t);
    if !t.is_finite() || !result.into_iter().all(f64::is_finite) {
        return Err(invalid("", "级联眼深度插值必须有限"));
    }
    Ok(result)
}
