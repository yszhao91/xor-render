//! 原所有者的forces职责；复用同一模型和执行合同。
use super::*;

/// 力场类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ForceFieldType {
    Gravity { strength: f32 },
    Wind { direction: Vec3, strength: f32 },
    Vortex { axis: Vec3, strength: f32 },
    Attractor { strength: f32 },
    Repulsor { strength: f32 },
}

/// 力场
#[derive(Debug, Clone)]
pub struct ForceField {
    pub position: Vec3,
    pub radius: f32,
    pub field_type: ForceFieldType,
}

impl ForceField {
    pub fn new(position: Vec3, field_type: ForceFieldType) -> Self {
        Self {
            position,
            radius: 10.0,
            field_type,
        }
    }

    pub fn apply(&self, particle: &mut Particle, dt: f32) {
        let to_particle = particle.position - self.position;
        let distance = to_particle.length();

        if distance > self.radius {
            return;
        }

        let falloff = 1.0 - (distance / self.radius);

        match self.field_type {
            ForceFieldType::Gravity { strength } => {
                particle.velocity.y -= strength * falloff * dt;
            }
            ForceFieldType::Wind {
                direction,
                strength,
            } => {
                particle.velocity += direction.normalize() * strength * falloff * dt;
            }
            ForceFieldType::Vortex { axis, strength } => {
                let tangent = axis.cross(to_particle).normalize();
                particle.velocity += tangent * strength * falloff * dt;
            }
            ForceFieldType::Attractor { strength } => {
                let direction = -to_particle.normalize();
                particle.velocity += direction * strength * falloff * dt;
            }
            ForceFieldType::Repulsor { strength } => {
                let direction = to_particle.normalize();
                particle.velocity += direction * strength * falloff * dt;
            }
        }
    }
}

/// 粒子属性曲线
#[derive(Debug, Clone)]
pub struct ParticlePropertyCurve {
    pub(super) keyframes: Vec<(f32, f32)>,
}

impl Default for ParticlePropertyCurve {
    fn default() -> Self {
        Self::new()
    }
}

impl ParticlePropertyCurve {
    pub fn new() -> Self {
        Self {
            keyframes: Vec::new(),
        }
    }

    pub fn add_keyframe(&mut self, time: f32, value: f32) {
        self.keyframes.push((time, value));
        self.keyframes
            .sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    }

    pub fn evaluate(&self, time: f32) -> f32 {
        if self.keyframes.is_empty() {
            return 0.0;
        }

        if time <= self.keyframes[0].0 {
            return self.keyframes[0].1;
        }

        if time >= self.keyframes.last().unwrap().0 {
            return self.keyframes.last().unwrap().1;
        }

        for i in 0..self.keyframes.len() - 1 {
            let (t0, v0) = self.keyframes[i];
            let (t1, v1) = self.keyframes[i + 1];

            if time >= t0 && time <= t1 {
                let t = (time - t0) / (t1 - t0);
                return v0 + (v1 - v0) * t;
            }
        }

        0.0
    }
}
