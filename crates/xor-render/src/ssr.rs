use xor_math::{Vec2, Vec3, Vec4};

/// SSR质量级别
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SsrQuality {
    Low,
    Medium,
    High,
    Ultra,
}

impl SsrQuality {
    pub fn max_steps(&self) -> u32 {
        match self {
            SsrQuality::Low => 16,
            SsrQuality::Medium => 32,
            SsrQuality::High => 64,
            SsrQuality::Ultra => 128,
        }
    }

    pub fn binary_search_steps(&self) -> u32 {
        match self {
            SsrQuality::Low => 4,
            SsrQuality::Medium => 8,
            SsrQuality::High => 12,
            SsrQuality::Ultra => 16,
        }
    }
}

/// SSR配置
#[derive(Debug, Clone)]
pub struct SsrConfig {
    /// 质量级别
    pub quality: SsrQuality,
    /// 最大光线距离
    pub max_ray_distance: f32,
    /// 步进大小
    pub step_size: f32,
    /// 厚度
    pub thickness: f32,
    /// 边缘衰减距离
    pub edge_fade_distance: f32,
    /// 菲涅尔强度
    pub fresnel_strength: f32,
    /// 粗糙度衰减
    pub roughness_fade: f32,
}

impl Default for SsrConfig {
    fn default() -> Self {
        Self {
            quality: SsrQuality::Medium,
            max_ray_distance: 100.0,
            step_size: 0.1,
            thickness: 0.5,
            edge_fade_distance: 0.1,
            fresnel_strength: 1.0,
            roughness_fade: 0.5,
        }
    }
}

/// 光线步进参数
#[derive(Debug, Clone)]
pub struct RayMarchParams {
    /// 起始位置（屏幕空间）
    pub start_pos: Vec3,
    /// 光线方向（屏幕空间）
    pub ray_dir: Vec3,
    /// 最大步数
    pub max_steps: u32,
    /// 步进大小
    pub step_size: f32,
}

impl RayMarchParams {
    pub fn new(start_pos: Vec3, ray_dir: Vec3, max_steps: u32, step_size: f32) -> Self {
        Self {
            start_pos,
            ray_dir,
            max_steps,
            step_size,
        }
    }
}

/// 反射结果
#[derive(Debug, Clone)]
pub struct ReflectionResult {
    /// 是否命中
    pub hit: bool,
    /// 命中位置（屏幕空间UV）
    pub hit_uv: Vec2,
    /// 反射强度
    pub strength: f32,
}

impl Default for ReflectionResult {
    fn default() -> Self {
        Self {
            hit: false,
            hit_uv: Vec2::ZERO,
            strength: 0.0,
        }
    }
}

/// SSR效果
pub struct SsrEffect {
    config: SsrConfig,
}

impl SsrEffect {
    pub fn new(config: SsrConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &SsrConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: SsrConfig) {
        self.config = config;
    }

    /// 计算边缘衰减
    pub fn calculate_edge_fade(&self, uv: Vec2) -> f32 {
        let fade_dist = self.config.edge_fade_distance;
        let x_fade = (uv.x / fade_dist)
            .min((1.0 - uv.x) / fade_dist)
            .clamp(0.0, 1.0);
        let y_fade = (uv.y / fade_dist)
            .min((1.0 - uv.y) / fade_dist)
            .clamp(0.0, 1.0);
        x_fade * y_fade
    }

    /// 计算菲涅尔反射
    pub fn calculate_fresnel(&self, view_dir: Vec3, normal: Vec3) -> f32 {
        let cos_theta = view_dir.dot(normal).abs();
        let fresnel = 1.0 - cos_theta;
        fresnel.powf(5.0) * self.config.fresnel_strength
    }

    /// 计算粗糙度衰减
    pub fn calculate_roughness_fade(&self, roughness: f32) -> f32 {
        (1.0 - roughness / self.config.roughness_fade).clamp(0.0, 1.0)
    }

    /// 执行光线步进
    pub fn ray_march(&self, params: &RayMarchParams) -> ReflectionResult {
        let mut current_pos = params.start_pos;
        let step = params.ray_dir * params.step_size;

        for _ in 0..params.max_steps {
            current_pos += step;

            // 检查是否超出屏幕
            if current_pos.x < 0.0
                || current_pos.x > 1.0
                || current_pos.y < 0.0
                || current_pos.y > 1.0
            {
                return ReflectionResult::default();
            }

            // 简化的命中检测（实际需要深度缓冲）
            if current_pos.z > 0.5 {
                let hit_uv = Vec2::new(current_pos.x, current_pos.y);
                let edge_fade = self.calculate_edge_fade(hit_uv);

                return ReflectionResult {
                    hit: true,
                    hit_uv,
                    strength: edge_fade,
                };
            }
        }

        ReflectionResult::default()
    }

    /// 应用SSR效果
    pub fn apply(&self, position: Vec3, normal: Vec3, view_dir: Vec3, roughness: f32) -> Vec4 {
        // 计算反射方向
        let reflect_dir = view_dir - normal * 2.0 * view_dir.dot(normal);

        // 光线步进
        let params = RayMarchParams::new(
            position,
            reflect_dir,
            self.config.quality.max_steps(),
            self.config.step_size,
        );

        let result = self.ray_march(&params);

        if !result.hit {
            return Vec4::ZERO;
        }

        // 计算最终强度
        let fresnel = self.calculate_fresnel(view_dir, normal);
        let roughness_fade = self.calculate_roughness_fade(roughness);
        let final_strength = result.strength * fresnel * roughness_fade;

        Vec4::new(result.hit_uv.x, result.hit_uv.y, 0.0, final_strength)
    }
}

impl Default for SsrEffect {
    fn default() -> Self {
        Self::new(SsrConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssr_quality_levels() {
        assert_eq!(SsrQuality::Low.max_steps(), 16);
        assert_eq!(SsrQuality::Medium.max_steps(), 32);
        assert_eq!(SsrQuality::High.max_steps(), 64);
        assert_eq!(SsrQuality::Ultra.max_steps(), 128);
    }

    #[test]
    fn test_ssr_config_default() {
        let config = SsrConfig::default();
        assert_eq!(config.quality, SsrQuality::Medium);
        assert_eq!(config.max_ray_distance, 100.0);
    }

    #[test]
    fn test_ssr_effect_creation() {
        let effect = SsrEffect::default();
        assert_eq!(effect.config().quality, SsrQuality::Medium);
    }

    #[test]
    fn test_edge_fade_center() {
        let effect = SsrEffect::default();
        let fade = effect.calculate_edge_fade(Vec2::new(0.5, 0.5));
        assert!(fade > 0.9);
    }

    #[test]
    fn test_edge_fade_corner() {
        let effect = SsrEffect::default();
        let fade = effect.calculate_edge_fade(Vec2::new(0.0, 0.0));
        assert!(fade < 0.1);
    }

    #[test]
    fn test_fresnel_calculation() {
        let effect = SsrEffect::default();
        let view_dir = Vec3::new(0.0, 0.0, 1.0);
        let normal = Vec3::new(0.0, 0.0, 1.0);
        let fresnel = effect.calculate_fresnel(view_dir, normal);
        assert!(fresnel < 0.1);
    }

    #[test]
    fn test_roughness_fade() {
        let effect = SsrEffect::default();
        let fade_smooth = effect.calculate_roughness_fade(0.0);
        let fade_rough = effect.calculate_roughness_fade(1.0);
        assert!(fade_smooth > fade_rough);
    }

    #[test]
    fn test_ray_march_params() {
        let params = RayMarchParams::new(Vec3::ZERO, Vec3::X, 32, 0.1);
        assert_eq!(params.max_steps, 32);
        assert_eq!(params.step_size, 0.1);
    }

    #[test]
    fn test_reflection_result_default() {
        let result = ReflectionResult::default();
        assert!(!result.hit);
        assert_eq!(result.strength, 0.0);
    }

    #[test]
    fn test_ssr_apply() {
        let effect = SsrEffect::default();
        let result = effect.apply(
            Vec3::new(0.5, 0.5, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 1.0),
            0.2,
        );
        assert!(result.w >= 0.0 && result.w <= 1.0);
    }
}
