//! 原所有者的atmosphere职责；复用同一模型和执行合同。
use super::*;

/// 大气散射参数
#[derive(Debug, Clone)]
pub struct AtmosphericScattering {
    /// Rayleigh散射系数（RGB）
    pub rayleigh_coefficient: Vec3,
    /// Mie散射系数
    pub mie_coefficient: f32,
    /// 太阳方向
    pub sun_direction: Vec3,
    /// 太阳强度
    pub sun_intensity: f32,
    /// 地球半径（米）
    pub planet_radius: f32,
    /// 大气层厚度（米）
    pub atmosphere_thickness: f32,
}

impl AtmosphericScattering {
    pub fn new() -> Self {
        Self {
            // 标准Rayleigh散射系数（蓝色散射更强）
            rayleigh_coefficient: Vec3::new(5.8e-6, 13.5e-6, 33.1e-6),
            mie_coefficient: 21e-6,
            sun_direction: Vec3::new(0.0, 1.0, 0.0).normalize(),
            sun_intensity: 20.0,
            planet_radius: 6371e3,
            atmosphere_thickness: 100e3,
        }
    }

    /// Rayleigh相位函数
    pub fn rayleigh_phase(&self, cos_theta: f32) -> f32 {
        let phase = 3.0 / (16.0 * std::f32::consts::PI);
        phase * (1.0 + cos_theta * cos_theta)
    }

    /// Mie相位函数（Henyey-Greenstein）
    pub fn mie_phase(&self, cos_theta: f32, g: f32) -> f32 {
        let g2 = g * g;
        let numerator = 1.0 - g2;
        let denominator = 4.0 * std::f32::consts::PI * (1.0 + g2 - 2.0 * g * cos_theta).powf(1.5);
        numerator / denominator
    }

    /// 计算光学深度
    pub fn optical_depth(&self, height: f32, scale_height: f32) -> f32 {
        (-height / scale_height).exp()
    }

    /// 计算散射
    pub fn calculate_scattering(&self, view_dir: Vec3, sample_point: Vec3) -> Vec3 {
        let to_sun = self.sun_direction;
        let cos_theta = view_dir.dot(to_sun);

        // 计算高度
        let height = sample_point.length() - self.planet_radius;
        let height_ratio = height / self.atmosphere_thickness;

        // Rayleigh散射
        let rayleigh_scale_height = 8000.0;
        let rayleigh_depth = self.optical_depth(height, rayleigh_scale_height);
        let rayleigh_scatter =
            self.rayleigh_coefficient * rayleigh_depth * self.rayleigh_phase(cos_theta);

        // Mie散射
        let mie_scale_height = 1200.0;
        let mie_depth = self.optical_depth(height, mie_scale_height);
        let mie_scatter =
            Vec3::splat(self.mie_coefficient * mie_depth * self.mie_phase(cos_theta, 0.76));

        // 组合散射
        let total_scatter = rayleigh_scatter + mie_scatter;
        total_scatter * self.sun_intensity * (1.0 - height_ratio).max(0.0)
    }

    /// 计算天空颜色
    pub fn calculate_sky_color(&self, view_dir: Vec3) -> Vec3 {
        let sample_point = Vec3::new(0.0, self.planet_radius + 1000.0, 0.0);
        self.calculate_scattering(view_dir, sample_point)
    }
}

impl Default for AtmosphericScattering {
    fn default() -> Self {
        Self::new()
    }
}

/// 程序化天空
#[derive(Debug, Clone)]
pub struct ProceduralSky {
    /// 大气散射
    pub atmosphere: AtmosphericScattering,
    /// 时间（0-24小时）
    pub time_of_day: f32,
    /// 云层密度
    pub cloud_density: f32,
    /// 星星可见度
    pub star_visibility: f32,
}

impl ProceduralSky {
    pub fn new() -> Self {
        Self {
            atmosphere: AtmosphericScattering::new(),
            time_of_day: 12.0,
            cloud_density: 0.3,
            star_visibility: 0.0,
        }
    }

    /// 设置时间
    pub fn set_time(&mut self, hours: f32) {
        self.time_of_day = hours.clamp(0.0, 24.0);
        self.update_sun_direction();
        self.update_star_visibility();
    }

    /// 更新太阳方向
    pub(super) fn update_sun_direction(&mut self) {
        // 将时间转换为角度（0-360度）
        // 12点正午太阳在头顶，0点午夜太阳在脚下
        let angle = ((self.time_of_day - 6.0) / 24.0) * 2.0 * std::f32::consts::PI;

        // 太阳从东方升起（6点），正午在头顶（12点），西方落下（18点）
        let y = angle.sin();
        let x = angle.cos();

        self.atmosphere.sun_direction = Vec3::new(x, y, 0.0).normalize();
    }

    /// 更新星星可见度
    pub(super) fn update_star_visibility(&mut self) {
        // 夜晚（18-6点）星星可见
        if self.time_of_day >= 18.0 || self.time_of_day <= 6.0 {
            self.star_visibility = 1.0;
        } else if self.time_of_day >= 6.0 && self.time_of_day <= 8.0 {
            // 日出渐变
            self.star_visibility = 1.0 - (self.time_of_day - 6.0) / 2.0;
        } else if self.time_of_day >= 16.0 && self.time_of_day <= 18.0 {
            // 日落渐变
            self.star_visibility = (self.time_of_day - 16.0) / 2.0;
        } else {
            self.star_visibility = 0.0;
        }
    }

    /// 获取天空颜色
    pub fn get_sky_color(&self, view_dir: Vec3) -> Vec3 {
        let mut color = self.atmosphere.calculate_sky_color(view_dir);

        // 添加云层影响
        if self.cloud_density > 0.0 {
            let cloud_factor = self.sample_clouds(view_dir);
            color = color.lerp(Vec3::splat(0.8), cloud_factor * self.cloud_density);
        }

        color
    }

    /// 采样云层（简化版本）
    pub(super) fn sample_clouds(&self, direction: Vec3) -> f32 {
        // 简单的噪声模拟
        let noise = (direction.x * 10.0).sin() * (direction.z * 10.0).cos();
        (noise * 0.5 + 0.5).clamp(0.0, 1.0)
    }

    /// 获取星星颜色
    pub fn get_star_color(&self, direction: Vec3) -> Vec3 {
        if self.star_visibility <= 0.0 {
            return Vec3::ZERO;
        }

        // 简单的星星模拟
        let star_density = 0.001;
        let hash = (direction.x * 12.9898 + direction.y * 78.233 + direction.z * 45.164).sin()
            * 43_758.547;
        let star = if hash.fract() < star_density {
            1.0
        } else {
            0.0
        };

        Vec3::splat(star * self.star_visibility)
    }
}

impl Default for ProceduralSky {
    fn default() -> Self {
        Self::new()
    }
}
