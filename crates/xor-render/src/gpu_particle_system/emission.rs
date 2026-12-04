//! 原所有者的emission职责；复用同一模型和执行合同。
use super::*;

/// 发射器形状
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EmitterShape {
    /// 点发射器
    Point,
    /// 球形发射器
    Sphere { radius: f32 },
    /// 锥形发射器
    Cone { radius: f32, angle: f32 },
    /// 盒形发射器
    Box { size: Vec3 },
}

/// 粒子发射器
#[derive(Debug, Clone)]
pub struct ParticleEmitter {
    /// 发射形状
    pub shape: EmitterShape,
    /// 位置
    pub position: Vec3,
    /// 发射速率（粒子/秒）
    pub emission_rate: f32,
    /// 粒子生命周期（秒）
    pub particle_lifetime: f32,
    /// 初始速度
    pub initial_velocity: Vec3,
    /// 速度随机范围
    pub velocity_randomness: f32,
    /// 是否启用
    pub enabled: bool,
    /// 累积时间
    pub accumulated_time: f32,
}

impl ParticleEmitter {
    /// 创建点发射器
    pub fn point(position: Vec3, emission_rate: f32, lifetime: f32) -> Self {
        Self {
            shape: EmitterShape::Point,
            position,
            emission_rate,
            particle_lifetime: lifetime,
            initial_velocity: Vec3::ZERO,
            velocity_randomness: 0.0,
            enabled: true,
            accumulated_time: 0.0,
        }
    }

    /// 创建球形发射器
    pub fn sphere(position: Vec3, radius: f32, emission_rate: f32, lifetime: f32) -> Self {
        Self {
            shape: EmitterShape::Sphere { radius },
            position,
            emission_rate,
            particle_lifetime: lifetime,
            initial_velocity: Vec3::ZERO,
            velocity_randomness: 0.0,
            enabled: true,
            accumulated_time: 0.0,
        }
    }

    /// 创建锥形发射器
    pub fn cone(
        position: Vec3,
        radius: f32,
        angle: f32,
        emission_rate: f32,
        lifetime: f32,
    ) -> Self {
        Self {
            shape: EmitterShape::Cone { radius, angle },
            position,
            emission_rate,
            particle_lifetime: lifetime,
            initial_velocity: Vec3::Y,
            velocity_randomness: 0.1,
            enabled: true,
            accumulated_time: 0.0,
        }
    }

    /// 创建盒形发射器
    pub fn box_emitter(position: Vec3, size: Vec3, emission_rate: f32, lifetime: f32) -> Self {
        Self {
            shape: EmitterShape::Box { size },
            position,
            emission_rate,
            particle_lifetime: lifetime,
            initial_velocity: Vec3::ZERO,
            velocity_randomness: 0.0,
            enabled: true,
            accumulated_time: 0.0,
        }
    }

    /// 更新发射器
    pub fn update(&mut self, delta_time: f32) -> u32 {
        if !self.enabled {
            return 0;
        }

        self.accumulated_time += delta_time;
        let particles_to_emit = (self.accumulated_time * self.emission_rate) as u32;
        self.accumulated_time -= particles_to_emit as f32 / self.emission_rate;

        particles_to_emit
    }
}
