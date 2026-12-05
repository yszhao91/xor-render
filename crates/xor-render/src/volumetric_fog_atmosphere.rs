/// 体积雾和大气散射系统
///
/// 提供真实的大气渲染和雾效
use rcmg_game::Vec3;

/// 雾类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FogType {
    /// 线性雾
    Linear,
    /// 指数雾
    Exponential,
    /// 指数平方雾
    ExponentialSquared,
}

/// 体积雾
#[derive(Debug, Clone)]
pub struct VolumetricFog {
    /// 雾密度
    pub density: f32,
    /// 高度衰减
    pub height_falloff: f32,
    /// 雾颜色
    pub color: Vec3,
    /// 雾类型
    pub fog_type: FogType,
    /// 起始距离
    pub start_distance: f32,
    /// 结束距离
    pub end_distance: f32,
}

impl VolumetricFog {
    /// 创建线性雾
    pub fn linear(start: f32, end: f32, color: Vec3) -> Self {
        Self {
            density: 1.0,
            height_falloff: 0.0,
            color,
            fog_type: FogType::Linear,
            start_distance: start,
            end_distance: end,
        }
    }

    /// 创建指数雾
    pub fn exponential(density: f32, color: Vec3) -> Self {
        Self {
            density,
            height_falloff: 0.0,
            color,
            fog_type: FogType::Exponential,
            start_distance: 0.0,
            end_distance: 1000.0,
        }
    }

    /// 创建指数平方雾
    pub fn exponential_squared(density: f32, color: Vec3) -> Self {
        Self {
            density,
            height_falloff: 0.0,
            color,
            fog_type: FogType::ExponentialSquared,
            start_distance: 0.0,
            end_distance: 1000.0,
        }
    }

    /// 计算雾因子
    pub fn calculate_fog_factor(&self, distance: f32) -> f32 {
        match self.fog_type {
            FogType::Linear => {
                let range = self.end_distance - self.start_distance;
                if range <= 0.0 {
                    return 1.0;
                }
                ((self.end_distance - distance) / range).clamp(0.0, 1.0)
            }
            FogType::Exponential => (-self.density * distance).exp().clamp(0.0, 1.0),
            FogType::ExponentialSquared => {
                let factor = self.density * distance;
                (-factor * factor).exp().clamp(0.0, 1.0)
            }
        }
    }

    /// 应用雾效果
    pub fn apply(&self, original_color: Vec3, distance: f32) -> Vec3 {
        let fog_factor = self.calculate_fog_factor(distance);
        original_color * fog_factor + self.color * (1.0 - fog_factor)
    }

    /// 计算高度雾因子
    pub fn calculate_height_fog(&self, height: f32, distance: f32) -> f32 {
        if self.height_falloff <= 0.0 {
            return self.calculate_fog_factor(distance);
        }

        let height_factor = (-height * self.height_falloff).exp();
        let distance_factor = self.calculate_fog_factor(distance);

        distance_factor * height_factor
    }
}

/// 体积光照
#[derive(Debug, Clone)]
pub struct VolumetricLighting {
    /// 步进次数
    pub step_count: u32,
    /// 步长
    pub step_size: f32,
    /// 散射因子
    pub scattering_factor: f32,
    /// 吸收因子
    pub absorption_factor: f32,
}

impl VolumetricLighting {
    pub fn new(step_count: u32, step_size: f32) -> Self {
        Self {
            step_count,
            step_size,
            scattering_factor: 0.1,
            absorption_factor: 0.05,
        }
    }

    /// 光线步进
    pub fn ray_march(&self, start: Vec3, direction: Vec3, max_distance: f32) -> f32 {
        let mut accumulated_light = 0.0;
        let mut transmittance = 1.0;

        let step_dir = direction * self.step_size;

        for i in 0..self.step_count {
            let t = i as f32 * self.step_size;
            if t > max_distance {
                break;
            }

            let sample_pos = start + step_dir * i as f32;

            // 简化的密度计算（实际应该采样3D纹理）
            let density = self.sample_density(sample_pos);

            // 计算散射和吸收
            let scattering = density * self.scattering_factor;
            let absorption = density * self.absorption_factor;

            // 累积光照
            accumulated_light += transmittance * scattering * self.step_size;

            // 更新透射率
            transmittance *= (-absorption * self.step_size).exp();

            if transmittance < 0.01 {
                break;
            }
        }

        accumulated_light
    }

    /// 采样密度（简化版本）
    fn sample_density(&self, position: Vec3) -> f32 {
        // 简单的高度衰减
        let height = position.y;
        if height < 0.0 {
            return 0.0;
        }
        (-height * 0.1).exp()
    }
}

#[cfg(test)]
mod tests;

#[path = "volumetric_fog_atmosphere/atmosphere.rs"]
mod atmosphere;
pub use atmosphere::AtmosphericScattering;
pub use atmosphere::ProceduralSky;
