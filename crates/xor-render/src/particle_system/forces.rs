//! 原所有者的forces职责；复用同一模型和执行合同。
use super::*;

/// 粒子力场
#[derive(Debug, Clone)]
pub enum ParticleForce {
    /// 重力
    Gravity(Vec3),
    /// 风力
    Wind { direction: Vec3, strength: f32 },
    /// 点吸引器
    PointAttractor { position: Vec3, strength: f32 },
    /// 点排斥器
    PointRepulsor { position: Vec3, strength: f32 },
}

impl ParticleForce {
    /// 计算作用在粒子上的力
    pub fn apply(&self, particle: &Particle) -> Vec3 {
        match self {
            ParticleForce::Gravity(g) => *g,
            ParticleForce::Wind {
                direction,
                strength,
            } => *direction * *strength,
            ParticleForce::PointAttractor { position, strength } => {
                let to_attractor = *position - particle.position;
                let distance = to_attractor.length();
                if distance > 0.001 {
                    to_attractor.normalize() * *strength / (distance * distance)
                } else {
                    Vec3::ZERO
                }
            }
            ParticleForce::PointRepulsor { position, strength } => {
                let from_repulsor = particle.position - *position;
                let distance = from_repulsor.length();
                if distance > 0.001 {
                    from_repulsor.normalize() * *strength / (distance * distance)
                } else {
                    Vec3::ZERO
                }
            }
        }
    }
}
