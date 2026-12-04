//! fine VB与生态材质frame共用规范顶点，物理三角法线保持原接口。
use super::HeightfieldPayload;
use xor_base::{XorError, XorResult};
#[cfg(test)]
mod tests;

/// 同fine来源的数值结果，不携带Render ABI或Editor对象。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeightfieldGridVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
}
/// 平滑局部法线故意未归一化；宿主应先逆转置，再归一化，与GPU四邻资源一致。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeightfieldMaterialFrameSample {
    pub local_position: [f32; 3],
    pub smooth_normal_local: [f32; 3],
}
pub fn generated_heightfield_grid_vertex(
    width: u32,
    height: u32,
    at: impl Fn(u32, u32) -> f32,
    size: [f32; 3],
    x: u32,
    z: u32,
) -> XorResult<HeightfieldGridVertex> {
    if width < 2
        || height < 2
        || x >= width
        || z >= height
        || size.iter().any(|v| !v.is_finite() || *v <= 0.)
    {
        return Err(error("规范fine顶点要求有效矩形目录、尺寸和坐标"));
    }
    let sample = |x, z| f64::from(at(x, z)) * f64::from(size[1]);
    let dx = f64::from(size[0]) / f64::from(width - 1);
    let dz = f64::from(size[2]) / f64::from(height - 1);
    let xl = x.saturating_sub(1);
    let xr = (x + 1).min(width - 1);
    let zl = z.saturating_sub(1);
    let zr = (z + 1).min(height - 1);
    let sx = (sample(xr, z) - sample(xl, z)) / (f64::from(xr - xl) * dx);
    let sz = (sample(x, zr) - sample(x, zl)) / (f64::from(zr - zl) * dz);
    let normal = normalized([-sx, 1., -sz])?;
    let tangent = normalized([1., sx, 0.])?;
    let position = [
        ((f64::from(x) / f64::from(width - 1) - 0.5) * f64::from(size[0])) as f32,
        sample(x, z) as f32,
        ((f64::from(z) / f64::from(height - 1) - 0.5) * f64::from(size[2])) as f32,
    ];
    if position.iter().any(|v| !v.is_finite() || v.abs() > 1.0e12) {
        return Err(error("规范fine顶点超出共同f32几何保守域"));
    }
    Ok(HeightfieldGridVertex {
        position,
        normal,
        tangent: [tangent[0], tangent[1], tangent[2], -1.],
        uv: [
            x as f32 / (width - 1) as f32,
            z as f32 / (height - 1) as f32,
        ],
    })
}
impl HeightfieldPayload {
    /// 不构造另一张法线图，直接借唯一源按原fine顶点算法求四邻角点。
    pub fn material_frame_sample(
        &self,
        size: [f32; 3],
        uv: [f32; 2],
    ) -> XorResult<Option<HeightfieldMaterialFrameSample>> {
        if uv.iter().any(|v| !v.is_finite()) {
            return Err(error("材质frame的UV必须有限"));
        }
        if uv.iter().any(|v| !(0. ..=1.).contains(v)) {
            return Ok(None);
        }
        let point = [
            uv[0] * (self.width() - 1) as f32,
            uv[1] * (self.height() - 1) as f32,
        ];
        let normal_lo = [point[0].floor() as u32, point[1].floor() as u32];
        let normal_hi = [
            (normal_lo[0] + 1).min(self.width() - 1),
            (normal_lo[1] + 1).min(self.height() - 1),
        ];
        let normal_f = [
            point[0] - normal_lo[0] as f32,
            point[1] - normal_lo[1] as f32,
        ];
        let vertex = |x, z| {
            generated_heightfield_grid_vertex(
                self.width(),
                self.height(),
                |x, z| self.heights()[(z * self.width() + x) as usize],
                size,
                x,
                z,
            )
        };
        let a = vertex(normal_lo[0], normal_lo[1])?.normal;
        let b = vertex(normal_hi[0], normal_lo[1])?.normal;
        let c = vertex(normal_lo[0], normal_hi[1])?.normal;
        let d = vertex(normal_hi[0], normal_hi[1])?.normal;
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let normal = std::array::from_fn(|i| {
            mix(
                mix(a[i], b[i], normal_f[0]),
                mix(c[i], d[i], normal_f[0]),
                normal_f[1],
            )
        });
        // 高程仍同原fine三角[a,c,b]/[b,c,d]；端点要保最后一完整cell。
        let lo = [
            normal_lo[0].min(self.width() - 2),
            normal_lo[1].min(self.height() - 2),
        ];
        let f = [point[0] - lo[0] as f32, point[1] - lo[1] as f32];
        let at = |x, z| {
            (f64::from(self.heights()[(z * self.width() + x) as usize]) * f64::from(size[1])) as f32
        };
        let [a, b, c, d] = [
            at(lo[0], lo[1]),
            at(lo[0] + 1, lo[1]),
            at(lo[0], lo[1] + 1),
            at(lo[0] + 1, lo[1] + 1),
        ];
        let y = if f[0] + f[1] <= 1. {
            a * (1. - f[0] - f[1]) + b * f[0] + c * f[1]
        } else {
            b * (1. - f[1]) + c * (1. - f[0]) + d * (f[0] + f[1] - 1.)
        };
        Ok(Some(HeightfieldMaterialFrameSample {
            local_position: [(uv[0] - 0.5) * size[0], y, (uv[1] - 0.5) * size[2]],
            smooth_normal_local: normal,
        }))
    }
}
fn normalized(value: [f64; 3]) -> XorResult<[f32; 3]> {
    if value.iter().any(|v| !v.is_finite()) {
        return Err(error("规范fine顶点梯度含非有限值"));
    }
    let maximum = value.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    let scaled = value.map(|v| v / maximum);
    let length = scaled.iter().map(|v| v * v).sum::<f64>().sqrt();
    Ok(scaled.map(|v| (v / length) as f32))
}
fn error(value: &str) -> XorError {
    XorError::message(value)
}
