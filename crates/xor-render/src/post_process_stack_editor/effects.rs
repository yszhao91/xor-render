//! 原所有者的effects职责；复用同一模型和执行合同。
use super::*;

/// SSAO效果
#[derive(Debug, Clone)]
pub struct SSAOEffect {
    pub radius: f32,
    pub intensity: f32,
    pub sample_count: usize,
    pub bias: f32,
    pub enabled: bool,
}

impl Default for SSAOEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl SSAOEffect {
    pub fn new() -> Self {
        Self {
            radius: 0.5,
            intensity: 1.0,
            sample_count: 16,
            bias: 0.025,
            enabled: true,
        }
    }

    pub fn compute_occlusion(&self, _position: Vec3, _normal: Vec3) -> f32 {
        if !self.enabled {
            return 1.0;
        }

        // 简化的SSAO计算
        let occlusion = 0.8;
        1.0 - (occlusion * self.intensity).min(1.0)
    }
}

/// 色彩分级效果
#[derive(Debug, Clone)]
pub struct ColorGradingEffect {
    pub saturation: f32,
    pub contrast: f32,
    pub brightness: f32,
    pub temperature: f32,
    pub tint: f32,
    pub enabled: bool,
}

impl Default for ColorGradingEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl ColorGradingEffect {
    pub fn new() -> Self {
        Self {
            saturation: 1.0,
            contrast: 1.0,
            brightness: 0.0,
            temperature: 0.0,
            tint: 0.0,
            enabled: true,
        }
    }

    pub fn apply(&self, color: Vec3) -> Vec3 {
        if !self.enabled {
            return color;
        }

        let mut result = color;

        // 亮度
        result += Vec3::splat(self.brightness);

        // 对比度
        result = (result - Vec3::splat(0.5)) * self.contrast + Vec3::splat(0.5);

        // 饱和度
        let luminance = result.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        result = Vec3::splat(luminance).lerp(result, self.saturation);

        // 色温
        result.x += self.temperature * 0.1;
        result.z -= self.temperature * 0.1;

        // 色调
        result.y += self.tint * 0.1;

        result.clamp(Vec3::ZERO, Vec3::ONE)
    }
}

/// 景深效果
#[derive(Debug, Clone)]
pub struct DepthOfFieldEffect {
    pub focus_distance: f32,
    pub focus_range: f32,
    pub bokeh_radius: f32,
    pub enabled: bool,
}

impl Default for DepthOfFieldEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl DepthOfFieldEffect {
    pub fn new() -> Self {
        Self {
            focus_distance: 10.0,
            focus_range: 5.0,
            bokeh_radius: 1.0,
            enabled: true,
        }
    }

    pub fn compute_blur(&self, depth: f32) -> f32 {
        if !self.enabled {
            return 0.0;
        }

        let distance_from_focus = (depth - self.focus_distance).abs();
        if distance_from_focus <= self.focus_range {
            0.0
        } else {
            ((distance_from_focus - self.focus_range) / self.focus_distance).min(1.0)
                * self.bokeh_radius
        }
    }
}
