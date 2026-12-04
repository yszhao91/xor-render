//! 厚度源空间的列主序节点linear；None未捕获，不能暗当identity。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelVolumeTransform {
    /// 与实际bake同一f64累计矩阵的linear部分，含祖先/settingsscale/镜像/shear。
    pub baked_from_mesh: [[f64; 3]; 3],
}
impl ModelVolumeTransform {
    /// 手建/builtin mesh须显式声明局部单位；不对未捕获模型隐式调用。
    pub const fn identity() -> Self {
        Self {
            baked_from_mesh: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }
    pub fn validate(&self) -> XorResult<()> {
        self.inverse_linear().map(|_| ())
    }
    /// 冷验证和消费者复用相同逆；不沿材质factor乘一个平均尺度。
    pub fn inverse_linear(&self) -> XorResult<[[f64; 3]; 3]> {
        let [a, b, c] = self.baked_from_mesh;
        if !a.iter().chain(&b).chain(&c).all(|v| v.is_finite()) {
            return Err(error());
        }
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let bc = cross(b, c);
        let determinant = (0..3).map(|i| a[i] * bc[i]).sum::<f64>();
        if !determinant.is_finite() || determinant == 0.0 {
            return Err(error());
        }
        let rows = [bc, cross(c, a), cross(a, b)].map(|r| r.map(|v| v / determinant));
        let columns: [[f64; 3]; 3] =
            std::array::from_fn(|column| std::array::from_fn(|row| rows[row][column]));
        if !columns.iter().flatten().all(|v| v.is_finite()) {
            return Err(error());
        }
        Ok(columns)
    }
}
fn error() -> XorError {
    XorError::message("体积源变换或其逆必须有限且可逆")
}
