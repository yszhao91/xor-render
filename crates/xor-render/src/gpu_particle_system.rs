/// GPU粒子系统
///
/// 提供GPU驱动的粒子模拟和渲染，支持百万级粒子
use rcmg_game::{Vec3, Vec4};

/// GPU缓冲句柄
pub type GpuBufferHandle = u64;

/// 计算管线句柄
pub type ComputePipelineHandle = u64;

/// 渲染管线句柄
pub type RenderPipelineHandle = u64;

/// 粒子模拟参数
#[derive(Debug, Clone)]
pub struct ParticleSimulation {
    /// 重力
    pub gravity: Vec3,
    /// 阻力系数
    pub drag: f32,
    /// 力场列表
    pub force_fields: Vec<ForceField>,
}

impl ParticleSimulation {
    pub fn new() -> Self {
        Self {
            gravity: Vec3::new(0.0, -9.8, 0.0),
            drag: 0.1,
            force_fields: Vec::new(),
        }
    }

    /// 添加力场
    pub fn add_force_field(&mut self, field: ForceField) {
        self.force_fields.push(field);
    }

    /// 模拟粒子
    pub fn simulate(&self, position: Vec3, velocity: Vec3, delta_time: f32) -> (Vec3, Vec3) {
        let mut acceleration = self.gravity;

        // 应用力场
        for field in &self.force_fields {
            acceleration += field.apply(position);
        }

        // 应用阻力
        let drag_force = -velocity * self.drag;
        acceleration += drag_force;

        // 更新速度和位置
        let new_velocity = velocity + acceleration * delta_time;
        let new_position = position + new_velocity * delta_time;

        (new_position, new_velocity)
    }
}

impl Default for ParticleSimulation {
    fn default() -> Self {
        Self::new()
    }
}

/// 粒子渲染配置
#[derive(Debug, Clone)]
pub struct ParticleRenderConfig {
    /// 粒子大小
    pub particle_size: f32,
    /// 颜色渐变（生命周期0.0-1.0）
    pub color_gradient: Vec<(f32, Vec4)>,
    /// 是否启用纹理动画
    pub texture_animation: bool,
    /// 纹理帧数
    pub texture_frames: u32,
}

impl ParticleRenderConfig {
    pub fn new(particle_size: f32) -> Self {
        Self {
            particle_size,
            color_gradient: vec![
                (0.0, Vec4::new(1.0, 1.0, 1.0, 1.0)),
                (1.0, Vec4::new(1.0, 1.0, 1.0, 0.0)),
            ],
            texture_animation: false,
            texture_frames: 1,
        }
    }

    /// 根据生命周期获取颜色
    pub fn get_color(&self, lifetime_ratio: f32) -> Vec4 {
        if self.color_gradient.is_empty() {
            return Vec4::ONE;
        }

        if self.color_gradient.len() == 1 {
            return self.color_gradient[0].1;
        }

        // 查找两个关键帧
        let mut prev = &self.color_gradient[0];
        let mut next = &self.color_gradient[self.color_gradient.len() - 1];

        for i in 0..self.color_gradient.len() - 1 {
            if lifetime_ratio >= self.color_gradient[i].0
                && lifetime_ratio <= self.color_gradient[i + 1].0
            {
                prev = &self.color_gradient[i];
                next = &self.color_gradient[i + 1];
                break;
            }
        }

        // 线性插值
        let t = (lifetime_ratio - prev.0) / (next.0 - prev.0);
        prev.1.lerp(next.1, t)
    }
}

/// GPU粒子系统
#[derive(Debug)]
pub struct GpuParticleSystem {
    /// 发射器列表
    pub emitters: Vec<ParticleEmitter>,
    /// 粒子模拟
    pub simulation: ParticleSimulation,
    /// 渲染配置
    pub render_config: ParticleRenderConfig,
    /// 粒子缓冲
    pub particle_buffer: GpuBufferHandle,
    /// 计算管线
    pub compute_pipeline: ComputePipelineHandle,
    /// 渲染管线
    pub render_pipeline: RenderPipelineHandle,
    /// 最大粒子数
    pub max_particles: u32,
    /// 当前粒子数
    pub active_particles: u32,
}

impl GpuParticleSystem {
    pub fn new(max_particles: u32) -> Self {
        Self {
            emitters: Vec::new(),
            simulation: ParticleSimulation::new(),
            render_config: ParticleRenderConfig::new(0.1),
            particle_buffer: 1,
            compute_pipeline: 1,
            render_pipeline: 1,
            max_particles,
            active_particles: 0,
        }
    }

    /// 添加发射器
    pub fn add_emitter(&mut self, emitter: ParticleEmitter) {
        self.emitters.push(emitter);
    }

    /// 更新粒子系统
    pub fn update(&mut self, delta_time: f32) {
        let mut new_particles = 0;

        for emitter in &mut self.emitters {
            new_particles += emitter.update(delta_time);
        }

        // 限制粒子数量
        if self.active_particles + new_particles > self.max_particles {
            new_particles = self.max_particles - self.active_particles;
        }

        self.active_particles += new_particles;
    }

    /// 获取粒子数量
    pub fn particle_count(&self) -> u32 {
        self.active_particles
    }

    /// 获取发射器数量
    pub fn emitter_count(&self) -> usize {
        self.emitters.len()
    }

    /// 清空所有粒子
    pub fn clear(&mut self) {
        self.active_particles = 0;
        self.emitters.clear();
    }
}

/// 粒子效果预设
pub mod presets {
    use super::*;

    /// 火焰效果
    pub fn fire_effect() -> (ParticleEmitter, ParticleRenderConfig) {
        let mut emitter = ParticleEmitter::cone(Vec3::ZERO, 0.5, 0.3, 100.0, 2.0);
        emitter.initial_velocity = Vec3::new(0.0, 2.0, 0.0);
        emitter.velocity_randomness = 0.5;

        let mut config = ParticleRenderConfig::new(0.2);
        config.color_gradient = vec![
            (0.0, Vec4::new(1.0, 1.0, 0.0, 1.0)), // 黄色
            (0.5, Vec4::new(1.0, 0.5, 0.0, 0.8)), // 橙色
            (1.0, Vec4::new(0.5, 0.0, 0.0, 0.0)), // 红色淡出
        ];

        (emitter, config)
    }

    /// 烟雾效果
    pub fn smoke_effect() -> (ParticleEmitter, ParticleRenderConfig) {
        let mut emitter = ParticleEmitter::sphere(Vec3::ZERO, 0.3, 50.0, 3.0);
        emitter.initial_velocity = Vec3::new(0.0, 1.0, 0.0);
        emitter.velocity_randomness = 0.3;

        let mut config = ParticleRenderConfig::new(0.5);
        config.color_gradient = vec![
            (0.0, Vec4::new(0.5, 0.5, 0.5, 0.8)),
            (1.0, Vec4::new(0.3, 0.3, 0.3, 0.0)),
        ];

        (emitter, config)
    }

    /// 爆炸效果
    pub fn explosion_effect() -> (ParticleEmitter, ParticleRenderConfig) {
        let mut emitter = ParticleEmitter::sphere(Vec3::ZERO, 0.1, 500.0, 1.0);
        emitter.initial_velocity = Vec3::ZERO;
        emitter.velocity_randomness = 5.0;

        let mut config = ParticleRenderConfig::new(0.15);
        config.color_gradient = vec![
            (0.0, Vec4::new(1.0, 1.0, 1.0, 1.0)),
            (0.3, Vec4::new(1.0, 0.8, 0.0, 1.0)),
            (0.7, Vec4::new(1.0, 0.3, 0.0, 0.5)),
            (1.0, Vec4::new(0.2, 0.2, 0.2, 0.0)),
        ];

        (emitter, config)
    }

    /// 魔法效果
    pub fn magic_effect() -> (ParticleEmitter, ParticleRenderConfig) {
        let mut emitter = ParticleEmitter::cone(Vec3::ZERO, 0.2, 0.5, 80.0, 1.5);
        emitter.initial_velocity = Vec3::new(0.0, 3.0, 0.0);
        emitter.velocity_randomness = 0.4;

        let mut config = ParticleRenderConfig::new(0.1);
        config.color_gradient = vec![
            (0.0, Vec4::new(0.5, 0.0, 1.0, 1.0)), // 紫色
            (0.5, Vec4::new(0.0, 0.5, 1.0, 0.8)), // 蓝色
            (1.0, Vec4::new(0.0, 1.0, 1.0, 0.0)), // 青色淡出
        ];
        config.texture_animation = true;
        config.texture_frames = 4;

        (emitter, config)
    }
}

#[cfg(test)]
mod tests;

#[path = "gpu_particle_system/emission.rs"]
mod emission;
pub use emission::EmitterShape;
pub use emission::ParticleEmitter;
#[path = "gpu_particle_system/forces.rs"]
mod forces;
pub use forces::ForceField;
pub use forces::ForceFieldType;
