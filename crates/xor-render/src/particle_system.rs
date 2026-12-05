use rcmg_game::{Vec3, Vec4};

/// 发射形状
#[derive(Debug, Clone, Copy)]
pub enum EmissionShape {
    /// 点发射
    Point,
    /// 球形发射
    Sphere { radius: f32 },
    /// 锥形发射
    Cone { angle: f32, radius: f32 },
    /// 盒形发射
    Box { size: Vec3 },
}

impl EmissionShape {
    /// 在形状内生成随机位置
    pub fn sample_position(&self, center: Vec3, _random: f32) -> Vec3 {
        match self {
            EmissionShape::Point => center,
            EmissionShape::Sphere { radius } => {
                // 简化：返回球面上的点
                center + Vec3::new(*radius, 0.0, 0.0)
            }
            EmissionShape::Cone { radius, .. } => {
                // 简化：返回锥底圆上的点
                center + Vec3::new(*radius, 0.0, 0.0)
            }
            EmissionShape::Box { size } => {
                // 简化：返回盒子中心
                center + *size * 0.5
            }
        }
    }
}

/// 粒子发射器
#[derive(Debug, Clone)]
pub struct ParticleEmitter {
    /// 位置
    position: Vec3,
    /// 发射速率（粒子/秒）
    emission_rate: f32,
    /// 粒子生命周期
    particle_lifetime: f32,
    /// 初始速度
    initial_velocity: Vec3,
    /// 速度随机性
    velocity_randomness: f32,
    /// 发射形状
    shape: EmissionShape,
    /// 是否启用
    enabled: bool,
}

impl ParticleEmitter {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            emission_rate: 10.0,
            particle_lifetime: 5.0,
            initial_velocity: Vec3::new(0.0, 1.0, 0.0),
            velocity_randomness: 0.1,
            shape: EmissionShape::Point,
            enabled: true,
        }
    }

    pub fn with_emission_rate(mut self, rate: f32) -> Self {
        self.emission_rate = rate.max(0.0);
        self
    }

    pub fn with_lifetime(mut self, lifetime: f32) -> Self {
        self.particle_lifetime = lifetime.max(0.0);
        self
    }

    pub fn with_velocity(mut self, velocity: Vec3) -> Self {
        self.initial_velocity = velocity;
        self
    }

    pub fn with_shape(mut self, shape: EmissionShape) -> Self {
        self.shape = shape;
        self
    }

    pub fn position(&self) -> Vec3 {
        self.position
    }

    pub fn emission_rate(&self) -> f32 {
        self.emission_rate
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// 计算应该发射的粒子数量
    pub fn particles_to_emit(&self, delta_time: f32) -> u32 {
        if !self.enabled {
            return 0;
        }
        (self.emission_rate * delta_time) as u32
    }

    /// 生成新粒子
    pub fn emit_particle(&self, random: f32) -> Particle {
        let position = self.shape.sample_position(self.position, random);
        let velocity = self.initial_velocity * (1.0 + self.velocity_randomness * (random - 0.5));

        Particle {
            position,
            velocity,
            lifetime: self.particle_lifetime,
            age: 0.0,
            size: 1.0,
            color: Vec4::ONE,
        }
    }
}

/// 粒子
#[derive(Debug, Clone, Copy)]
pub struct Particle {
    /// 位置
    pub position: Vec3,
    /// 速度
    pub velocity: Vec3,
    /// 生命周期
    pub lifetime: f32,
    /// 年龄
    pub age: f32,
    /// 大小
    pub size: f32,
    /// 颜色
    pub color: Vec4,
}

impl Particle {
    /// 更新粒子
    pub fn update(&mut self, delta_time: f32) {
        self.age += delta_time;
        self.position += self.velocity * delta_time;
    }

    /// 是否存活
    pub fn is_alive(&self) -> bool {
        self.age < self.lifetime
    }

    /// 生命周期进度（0-1）
    pub fn life_progress(&self) -> f32 {
        (self.age / self.lifetime).min(1.0)
    }
}

/// GPU粒子系统
pub struct ParticleSystem {
    /// 最大粒子数
    max_particles: usize,
    /// 粒子池
    particles: Vec<Particle>,
    /// 发射器列表
    emitters: Vec<ParticleEmitter>,
    /// 力场列表
    forces: Vec<ParticleForce>,
    /// 累积时间（用于发射）
    accumulated_time: f32,
}

impl ParticleSystem {
    pub fn new(max_particles: usize) -> Self {
        Self {
            max_particles,
            particles: Vec::with_capacity(max_particles),
            emitters: Vec::new(),
            forces: Vec::new(),
            accumulated_time: 0.0,
        }
    }

    pub fn add_emitter(&mut self, emitter: ParticleEmitter) {
        self.emitters.push(emitter);
    }

    pub fn add_force(&mut self, force: ParticleForce) {
        self.forces.push(force);
    }

    pub fn clear_forces(&mut self) {
        self.forces.clear();
    }

    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }

    pub fn max_particles(&self) -> usize {
        self.max_particles
    }

    pub fn emitter_count(&self) -> usize {
        self.emitters.len()
    }

    /// 更新粒子系统
    pub fn update(&mut self, delta_time: f32) {
        self.accumulated_time += delta_time;

        // 移除死亡粒子
        self.particles.retain(|p| p.is_alive());

        // 发射新粒子
        for emitter in &self.emitters {
            let to_emit = emitter.particles_to_emit(delta_time);
            for i in 0..to_emit {
                if self.particles.len() >= self.max_particles {
                    break;
                }
                let random = (i as f32 / to_emit as f32).fract();
                self.particles.push(emitter.emit_particle(random));
            }
        }

        // 更新粒子
        for particle in &mut self.particles {
            // 应用力场
            let mut total_force = Vec3::ZERO;
            for force in &self.forces {
                total_force += force.apply(particle);
            }

            // 更新速度和位置
            particle.velocity += total_force * delta_time;
            particle.update(delta_time);
        }
    }

    /// 重置系统
    pub fn reset(&mut self) {
        self.particles.clear();
        self.accumulated_time = 0.0;
    }

    /// 获取粒子引用
    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }
}

#[cfg(test)]
mod tests;

#[path = "particle_system/forces.rs"]
mod forces;
pub use forces::ParticleForce;
