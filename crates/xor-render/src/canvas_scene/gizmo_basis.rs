//! 工具作者轴到当前渲染坐标的刚体基底；显示、命中与编辑量共享此合同。
use super::CanvasGizmoAxis;
use rcmg_core::{Mat4, Quat};
use rcmg_game::Vec3;

/// 只旋转工具轴，不跟随对象自身缩放；单位比例只作用于移动编辑量。
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasGizmoBasis {
    pub rotation_xyzw: [f32; 4],
    /// 一作者长度单位对应的渲染长度；世界视图为米/作者单位。
    pub units_per_author_unit: f64,
}

impl Default for CanvasGizmoBasis {
    fn default() -> Self {
        Self {
            rotation_xyzw: [0., 0., 0., 1.],
            units_per_author_unit: 1.,
        }
    }
}

impl CanvasGizmoBasis {
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// 无效显式基底由原场景预检拒绝，不能静默退回世界 XYZ。
    pub fn validate(self) -> Result<(), &'static str> {
        if self.rotation_xyzw.iter().any(|v| !v.is_finite())
            || (self.rotation().length_squared() - 1.).abs() > 1e-5
            || !self.units_per_author_unit.is_finite()
            || self.units_per_author_unit <= 0.
        {
            return Err("Gizmo 基底必须为单位旋转且长度比例有限正值");
        }
        Ok(())
    }

    fn rotation(self) -> Quat {
        let [x, y, z, w] = self.rotation_xyzw;
        Quat::from_xyzw(x, y, z, w)
    }

    /// 轴名仍是作者 X/Y/Z；返回值用于同一渲染坐标中的投影和拾取。
    pub fn axis_direction(self, axis: CanvasGizmoAxis) -> [f32; 3] {
        let [x, y, z] = axis.direction();
        let direction = self.rotation().mul_vec3(Vec3::new(x, y, z));
        [direction.x, direction.y, direction.z]
    }

    /// 原工具网格保持规范 XYZ，一次实例矩阵提供与拾取一致的旋转和平移。
    pub fn transform(self, position: [f32; 3]) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            Vec3::ONE,
            self.rotation(),
            Vec3::new(position[0], position[1], position[2]),
        )
    }

    /// 只有长度换算；角度与比例不调用此函数，且禁止输出溢出或非零下溢。
    pub fn author_distance(self, rendered_distance: f32) -> Option<f32> {
        let value = f64::from(rendered_distance) / self.units_per_author_unit;
        let result = value as f32;
        (value.is_finite() && result.is_finite() && (value == 0. || result != 0.)).then_some(result)
    }
}

#[cfg(test)]
mod tests;
