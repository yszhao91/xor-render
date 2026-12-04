/// 中文说明：体积光渲染系统
///
/// 实现基于Ray Marching的体积光效果，支持：
/// - 定向光的体积光（光束效果）
/// - 点光源的体积光（光晕效果）
/// - 聚光灯的体积光（光锥效果）
/// - 可配置的采样步数和性能优化
use crate::light::{DirectionalLight, PointLight, SpotLight};

/// 中文说明：体积光渲染器
#[derive(Debug, Clone, PartialEq)]
pub struct VolumetricLight {
    /// 体积光类型
    light_type: VolumetricLightType,
    /// 配置参数
    config: VolumetricLightConfig,
    /// 是否启用
    enabled: bool,
}

impl VolumetricLight {
    /// 获取体积光类型
    pub fn light_type(&self) -> VolumetricLightType {
        self.light_type
    }

    /// 获取配置
    pub fn config(&self) -> &VolumetricLightConfig {
        &self.config
    }

    /// 获取可变配置
    pub fn config_mut(&mut self) -> &mut VolumetricLightConfig {
        &mut self.config
    }

    /// 是否启用
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// 设置启用状态
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// 计算定向光的体积光贡献
    ///
    /// 参数：
    /// - light: 定向光源
    /// - ray_origin: 光线起点（相机位置）
    /// - ray_direction: 光线方向（归一化）
    ///
    /// 返回：体积光强度 [r, g, b]
    pub fn compute_directional(
        &self,
        light: &DirectionalLight,
        ray_origin: [f32; 3],
        ray_direction: [f32; 3],
    ) -> [f32; 3] {
        if !self.enabled {
            return [0.0, 0.0, 0.0];
        }

        let step_size = self.config.max_distance / self.config.num_samples as f32;
        let mut accumulated_light = [0.0, 0.0, 0.0];
        let mut transmittance = 1.0;

        // Ray Marching主循环
        for i in 0..self.config.num_samples {
            let t = i as f32 * step_size;
            let _sample_pos = [
                ray_origin[0] + ray_direction[0] * t,
                ray_origin[1] + ray_direction[1] * t,
                ray_origin[2] + ray_direction[2] * t,
            ];

            // 计算光线方向与采样点的夹角（用于散射计算）
            let light_dir = normalize(light.direction);
            let view_dir = normalize(ray_direction);
            let cos_angle = dot(light_dir, view_dir);

            // Henyey-Greenstein相位函数（简化版）
            let phase = phase_function(cos_angle, self.config.scattering);

            // 计算散射光强度
            let scatter_strength = self.config.density * phase * step_size;

            // 累积光照
            accumulated_light[0] +=
                light.color.r * light.color.intensity * scatter_strength * transmittance;
            accumulated_light[1] +=
                light.color.g * light.color.intensity * scatter_strength * transmittance;
            accumulated_light[2] +=
                light.color.b * light.color.intensity * scatter_strength * transmittance;

            // 更新透射率
            transmittance *= (-self.config.attenuation * self.config.density * step_size).exp();

            // 早期退出优化
            if transmittance < 0.01 {
                break;
            }
        }

        accumulated_light
    }

    /// 计算点光源的体积光贡献
    pub fn compute_point(
        &self,
        light: &PointLight,
        ray_origin: [f32; 3],
        ray_direction: [f32; 3],
    ) -> [f32; 3] {
        if !self.enabled {
            return [0.0, 0.0, 0.0];
        }

        let step_size = self.config.max_distance / self.config.num_samples as f32;
        let mut accumulated_light = [0.0, 0.0, 0.0];
        let mut transmittance = 1.0;

        for i in 0..self.config.num_samples {
            let t = i as f32 * step_size;
            let sample_pos = [
                ray_origin[0] + ray_direction[0] * t,
                ray_origin[1] + ray_direction[1] * t,
                ray_origin[2] + ray_direction[2] * t,
            ];

            // 计算到光源的距离
            let to_light = [
                light.position[0] - sample_pos[0],
                light.position[1] - sample_pos[1],
                light.position[2] - sample_pos[2],
            ];
            let distance = length(to_light);

            // 超出光源范围则跳过
            if distance > light.range {
                continue;
            }

            // 计算衰减
            let attenuation = 1.0 / (1.0 + light.attenuation * distance * distance);

            // 计算散射
            let light_dir = normalize(to_light);
            let view_dir = normalize(ray_direction);
            let cos_angle = dot(light_dir, view_dir);
            let phase = phase_function(cos_angle, self.config.scattering);

            let scatter_strength = self.config.density * phase * step_size * attenuation;

            accumulated_light[0] +=
                light.color.r * light.color.intensity * scatter_strength * transmittance;
            accumulated_light[1] +=
                light.color.g * light.color.intensity * scatter_strength * transmittance;
            accumulated_light[2] +=
                light.color.b * light.color.intensity * scatter_strength * transmittance;

            transmittance *= (-self.config.attenuation * self.config.density * step_size).exp();

            if transmittance < 0.01 {
                break;
            }
        }

        accumulated_light
    }

    /// 计算聚光灯的体积光贡献
    pub fn compute_spot(
        &self,
        light: &SpotLight,
        ray_origin: [f32; 3],
        ray_direction: [f32; 3],
    ) -> [f32; 3] {
        if !self.enabled {
            return [0.0, 0.0, 0.0];
        }

        let step_size = self.config.max_distance / self.config.num_samples as f32;
        let mut accumulated_light = [0.0, 0.0, 0.0];
        let mut transmittance = 1.0;

        let cos_inner = light.inner_angle.cos();
        let cos_outer = light.outer_angle.cos();

        for i in 0..self.config.num_samples {
            let t = i as f32 * step_size;
            let sample_pos = [
                ray_origin[0] + ray_direction[0] * t,
                ray_origin[1] + ray_direction[1] * t,
                ray_origin[2] + ray_direction[2] * t,
            ];

            let to_light = [
                light.position[0] - sample_pos[0],
                light.position[1] - sample_pos[1],
                light.position[2] - sample_pos[2],
            ];
            let distance = length(to_light);

            if distance > light.range {
                continue;
            }

            // 计算聚光灯锥形衰减
            let light_dir_norm = normalize(to_light);
            let spot_dir = normalize(light.direction);
            let cos_angle = dot(light_dir_norm, [-spot_dir[0], -spot_dir[1], -spot_dir[2]]);

            // 在锥形范围外则跳过
            if cos_angle < cos_outer {
                continue;
            }

            // 计算聚光灯强度（平滑过渡）
            let spot_intensity = if cos_angle > cos_inner {
                1.0
            } else {
                ((cos_angle - cos_outer) / (cos_inner - cos_outer)).max(0.0)
            };

            // 距离衰减
            let attenuation = 1.0 / (1.0 + light.attenuation * distance * distance);

            // 散射计算
            let view_dir = normalize(ray_direction);
            let phase = phase_function(dot(light_dir_norm, view_dir), self.config.scattering);

            let scatter_strength =
                self.config.density * phase * step_size * attenuation * spot_intensity;

            accumulated_light[0] +=
                light.color.r * light.color.intensity * scatter_strength * transmittance;
            accumulated_light[1] +=
                light.color.g * light.color.intensity * scatter_strength * transmittance;
            accumulated_light[2] +=
                light.color.b * light.color.intensity * scatter_strength * transmittance;

            transmittance *= (-self.config.attenuation * self.config.density * step_size).exp();

            if transmittance < 0.01 {
                break;
            }
        }

        accumulated_light
    }
}

// 辅助函数

#[cfg(test)]
mod tests;

#[path = "volumetric_light/configuration.rs"]
mod configuration;
pub use configuration::VolumetricLightConfig;
pub use configuration::VolumetricLightType;

#[path = "volumetric_light/math.rs"]
mod math;
use math::dot;
use math::length;
use math::normalize;
use math::phase_function;

#[path = "volumetric_light/construction.rs"]
mod construction;
