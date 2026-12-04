/// 后处理效果系统
///
/// 提供可组合的后处理效果栈，支持多种常见的屏幕空间效果
use std::collections::HashMap;

/// 后处理效果类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PostProcessEffect {
    /// 泛光效果
    Bloom,
    /// 色调映射
    ToneMapping,
    /// 环境光遮蔽 (SSAO)
    SSAO,
    /// 屏幕空间反射 (SSR)
    SSR,
    /// 景深效果
    DepthOfField,
    /// 运动模糊
    MotionBlur,
    /// 色差
    ChromaticAberration,
    /// 晕影效果
    Vignette,
    /// 颜色分级
    ColorGrading,
    /// 抗锯齿 (FXAA/TAA)
    AntiAliasing,
}

/// 泛光参数
#[derive(Debug, Clone)]
pub struct BloomParams {
    /// 阈值（亮度超过此值才会泛光）
    pub threshold: f32,
    /// 强度
    pub intensity: f32,
    /// 模糊半径
    pub blur_radius: u32,
}

impl Default for BloomParams {
    fn default() -> Self {
        Self {
            threshold: 1.0,
            intensity: 0.5,
            blur_radius: 5,
        }
    }
}

/// 色调映射类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneMappingType {
    /// Reinhard 色调映射
    Reinhard,
    /// ACES 电影色调映射
    ACES,
    /// Uncharted 2 色调映射
    Uncharted2,
}

/// 色调映射参数
#[derive(Debug, Clone)]
pub struct ToneMappingParams {
    /// 色调映射类型
    pub tone_mapping_type: ToneMappingType,
    /// 曝光值
    pub exposure: f32,
}

impl Default for ToneMappingParams {
    fn default() -> Self {
        Self {
            tone_mapping_type: ToneMappingType::ACES,
            exposure: 1.0,
        }
    }
}

/// SSAO 参数
#[derive(Debug, Clone)]
pub struct SSAOParams {
    /// 采样半径
    pub radius: f32,
    /// 采样数量
    pub sample_count: u32,
    /// 强度
    pub intensity: f32,
    /// 偏移值（避免自遮挡）
    pub bias: f32,
}

impl Default for SSAOParams {
    fn default() -> Self {
        Self {
            radius: 0.5,
            sample_count: 16,
            intensity: 1.0,
            bias: 0.025,
        }
    }
}

/// 景深参数
#[derive(Debug, Clone)]
pub struct DepthOfFieldParams {
    /// 焦距
    pub focal_distance: f32,
    /// 焦点范围
    pub focal_range: f32,
    /// 光圈大小（控制模糊强度）
    pub aperture: f32,
}

impl Default for DepthOfFieldParams {
    fn default() -> Self {
        Self {
            focal_distance: 10.0,
            focal_range: 5.0,
            aperture: 0.1,
        }
    }
}

/// 色差参数
#[derive(Debug, Clone)]
pub struct ChromaticAberrationParams {
    /// 强度
    pub intensity: f32,
}

impl Default for ChromaticAberrationParams {
    fn default() -> Self {
        Self { intensity: 0.5 }
    }
}

/// 晕影参数
#[derive(Debug, Clone)]
pub struct VignetteParams {
    /// 强度
    pub intensity: f32,
    /// 平滑度
    pub smoothness: f32,
}

impl Default for VignetteParams {
    fn default() -> Self {
        Self {
            intensity: 0.5,
            smoothness: 0.5,
        }
    }
}

/// 颜色分级参数
#[derive(Debug, Clone)]
pub struct ColorGradingParams {
    /// 对比度
    pub contrast: f32,
    /// 饱和度
    pub saturation: f32,
    /// 色温
    pub temperature: f32,
    /// 色调
    pub tint: f32,
}

impl Default for ColorGradingParams {
    fn default() -> Self {
        Self {
            contrast: 1.0,
            saturation: 1.0,
            temperature: 0.0,
            tint: 0.0,
        }
    }
}

/// 后处理效果参数
#[derive(Debug, Clone)]
pub enum PostProcessParams {
    Bloom(BloomParams),
    ToneMapping(ToneMappingParams),
    SSAO(SSAOParams),
    DepthOfField(DepthOfFieldParams),
    ChromaticAberration(ChromaticAberrationParams),
    Vignette(VignetteParams),
    ColorGrading(ColorGradingParams),
}

/// 后处理效果栈
///
/// 管理多个后处理效果的执行顺序和参数
pub struct PostProcessStack {
    /// 效果列表（按执行顺序）
    effects: Vec<PostProcessEffect>,
    /// 效果参数
    params: HashMap<PostProcessEffect, PostProcessParams>,
    /// 是否启用
    enabled: bool,
}

impl PostProcessStack {
    /// 创建新的后处理栈
    pub fn new() -> Self {
        Self {
            effects: Vec::new(),
            params: HashMap::new(),
            enabled: true,
        }
    }

    /// 添加效果
    pub fn add_effect(&mut self, effect: PostProcessEffect, params: PostProcessParams) {
        if !self.effects.contains(&effect) {
            self.effects.push(effect);
        }
        self.params.insert(effect, params);
    }

    /// 移除效果
    pub fn remove_effect(&mut self, effect: PostProcessEffect) {
        self.effects.retain(|e| *e != effect);
        self.params.remove(&effect);
    }

    /// 获取效果参数
    pub fn get_params(&self, effect: PostProcessEffect) -> Option<&PostProcessParams> {
        self.params.get(&effect)
    }

    /// 获取可变效果参数
    pub fn get_params_mut(&mut self, effect: PostProcessEffect) -> Option<&mut PostProcessParams> {
        self.params.get_mut(&effect)
    }

    /// 获取所有效果（按执行顺序）
    pub fn effects(&self) -> &[PostProcessEffect] {
        &self.effects
    }

    /// 设置效果顺序
    pub fn set_order(&mut self, effects: Vec<PostProcessEffect>) {
        // 只保留已添加的效果
        self.effects = effects
            .into_iter()
            .filter(|e| self.params.contains_key(e))
            .collect();
    }

    /// 启用/禁用后处理
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// 是否启用
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// 清空所有效果
    pub fn clear(&mut self) {
        self.effects.clear();
        self.params.clear();
    }
}

impl Default for PostProcessStack {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
