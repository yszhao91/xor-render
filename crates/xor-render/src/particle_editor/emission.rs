//! 原所有者的emission职责；复用同一模型和执行合同。
use super::*;

/// 粒子发射器形状
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EmitterShape {
    Point,
    Sphere { radius: f32 },
    Box { size: Vec3 },
    Cone { radius: f32, angle: f32 },
    Circle { radius: f32 },
}

/// 粒子发射器
#[derive(Debug, Clone)]
pub struct ParticleEmitter {
    pub position: Vec3,
    pub shape: EmitterShape,
    pub emission_rate: f32,
    pub particle_lifetime: f32,
    pub initial_velocity: Vec3,
    pub velocity_randomness: f32,
    pub max_particles: usize,
}

impl ParticleEmitter {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            shape: EmitterShape::Point,
            emission_rate: 10.0,
            particle_lifetime: 2.0,
            initial_velocity: Vec3::new(0.0, 1.0, 0.0),
            velocity_randomness: 0.1,
            max_particles: 1000,
        }
    }

    pub fn with_shape(mut self, shape: EmitterShape) -> Self {
        self.shape = shape;
        self
    }

    pub fn with_emission_rate(mut self, rate: f32) -> Self {
        self.emission_rate = rate;
        self
    }

    pub fn with_lifetime(mut self, lifetime: f32) -> Self {
        self.particle_lifetime = lifetime;
        self
    }

    pub fn emit(&self, count: usize) -> Vec<Particle> {
        let mut particles = Vec::new();
        for _ in 0..count.min(self.max_particles) {
            let position = self.get_spawn_position();
            let velocity = self.get_initial_velocity();
            particles.push(Particle {
                position,
                velocity,
                lifetime: self.particle_lifetime,
                age: 0.0,
                size: 1.0,
                color: Vec4::ONE,
                rotation: 0.0,
            });
        }
        particles
    }

    pub(super) fn get_spawn_position(&self) -> Vec3 {
        match self.shape {
            EmitterShape::Point => self.position,
            EmitterShape::Sphere { radius } => {
                let theta = rand::random::<f32>() * 2.0 * std::f32::consts::PI;
                let phi = rand::random::<f32>() * std::f32::consts::PI;
                let r = rand::random::<f32>() * radius;
                self.position
                    + Vec3::new(
                        r * phi.sin() * theta.cos(),
                        r * phi.sin() * theta.sin(),
                        r * phi.cos(),
                    )
            }
            EmitterShape::Box { size } => {
                self.position
                    + Vec3::new(
                        (rand::random::<f32>() - 0.5) * size.x,
                        (rand::random::<f32>() - 0.5) * size.y,
                        (rand::random::<f32>() - 0.5) * size.z,
                    )
            }
            EmitterShape::Cone { radius, angle } => {
                let theta = rand::random::<f32>() * 2.0 * std::f32::consts::PI;
                let r = rand::random::<f32>() * radius;
                let h = rand::random::<f32>() * angle.tan();
                self.position + Vec3::new(r * theta.cos(), h, r * theta.sin())
            }
            EmitterShape::Circle { radius } => {
                let theta = rand::random::<f32>() * 2.0 * std::f32::consts::PI;
                let r = rand::random::<f32>() * radius;
                self.position + Vec3::new(r * theta.cos(), 0.0, r * theta.sin())
            }
        }
    }

    pub(super) fn get_initial_velocity(&self) -> Vec3 {
        let randomness = Vec3::new(
            (rand::random::<f32>() - 0.5) * self.velocity_randomness,
            (rand::random::<f32>() - 0.5) * self.velocity_randomness,
            (rand::random::<f32>() - 0.5) * self.velocity_randomness,
        );
        self.initial_velocity + randomness
    }
}

/// 粒子
#[derive(Debug, Clone)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub lifetime: f32,
    pub age: f32,
    pub size: f32,
    pub color: Vec4,
    pub rotation: f32,
}

impl Particle {
    pub fn update(&mut self, dt: f32) {
        self.position += self.velocity * dt;
        self.age += dt;
    }

    pub fn is_alive(&self) -> bool {
        self.age < self.lifetime
    }

    pub fn life_ratio(&self) -> f32 {
        (self.age / self.lifetime).min(1.0)
    }
}
