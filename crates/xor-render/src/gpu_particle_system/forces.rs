//! 原所有者的forces职责；复用同一模型和执行合同。
use super::*;

/// 力场类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ForceFieldType {
    /// 点力场（吸引/排斥）
    Point,
    /// 方向力场（风）
    Directional,
    /// 涡旋力场
    Vortex,
}

/// 力场
#[derive(Debug, Clone)]
pub struct ForceField {
    /// 力场类型
    pub field_type: ForceFieldType,
    /// 位置
    pub position: Vec3,
    /// 方向
    pub direction: Vec3,
    /// 强度
    pub strength: f32,
    /// 影响半径
    pub radius: f32,
}

impl ForceField {
    /// 创建点力场
    pub fn point(position: Vec3, strength: f32, radius: f32) -> Self {
        Self {
            field_type: ForceFieldType::Point,
            position,
            direction: Vec3::ZERO,
            strength,
            radius,
        }
    }

    /// 创建方向力场
    pub fn directional(direction: Vec3, strength: f32) -> Self {
        Self {
            field_type: ForceFieldType::Directional,
            position: Vec3::ZERO,
            direction: direction.normalize(),
            strength,
            radius: f32::INFINITY,
        }
    }

    /// 创建涡旋力场
    pub fn vortex(position: Vec3, axis: Vec3, strength: f32, radius: f32) -> Self {
        Self {
            field_type: ForceFieldType::Vortex,
            position,
            direction: axis.normalize(),
            strength,
            radius,
        }
    }

    /// 计算力场对粒子的影响
    pub fn apply(&self, particle_pos: Vec3) -> Vec3 {
        match self.field_type {
            ForceFieldType::Point => {
                let to_field = self.position - particle_pos;
                let distance = to_field.length();
                if distance > self.radius || distance < 0.001 {
                    return Vec3::ZERO;
                }
                let attenuation = 1.0 - (distance / self.radius);
                to_field.normalize() * self.strength * attenuation
            }
            ForceFieldType::Directional => self.direction * self.strength,
            ForceFieldType::Vortex => {
                let to_field = particle_pos - self.position;
                let distance = to_field.length();
                if distance > self.radius || distance < 0.001 {
                    return Vec3::ZERO;
                }
                let tangent = self.direction.cross(to_field).normalize();
                let attenuation = 1.0 - (distance / self.radius);
                tangent * self.strength * attenuation
            }
        }
    }
}
