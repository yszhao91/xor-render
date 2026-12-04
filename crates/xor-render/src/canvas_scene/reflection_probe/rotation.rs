//! Editor与Runtime复用同一欧拉→四元数合同，不产生第二份旋转权威。
use super::{CanvasReflectionProbeError as Error, CanvasSceneReflectionProbe as Probe};

impl Probe {
    /// 原对象采用Rz*Ry*Rx；先以f64约减，任意有限f32作者角不溢出。
    pub fn rotation_from_degrees(degrees: [f32; 3]) -> Result<[f32; 4], Error> {
        if degrees.iter().any(|v| !v.is_finite()) {
            return Err(Error::new("探针旋转必须有限"));
        }
        let [x, y, z] = degrees.map(|v| (f64::from(v) % 360.0).to_radians() * 0.5);
        let (sx, cx) = x.sin_cos();
        let (sy, cy) = y.sin_cos();
        let (sz, cz) = z.sin_cos();
        Ok([
            (sx * cy * cz - cx * sy * sz) as f32,
            (cx * sy * cz + sx * cy * sz) as f32,
            (cx * cy * sz - sx * sy * cz) as f32,
            (cx * cy * cz + sx * sy * sz) as f32,
        ])
    }
}
