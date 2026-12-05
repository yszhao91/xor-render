/// 高级后处理系统
///
/// 提供HDR、Bloom、SSAO、TAA、色调映射等高级后处理效果
use rcmg_game::{Vec2, Vec3};

/// 纹理句柄
pub type TextureHandle = u64;

/// Bloom效果
#[derive(Debug)]
pub struct BloomPass {
    /// 亮度阈值
    pub threshold: f32,
    /// Bloom强度
    pub intensity: f32,
    /// 模糊迭代次数
    pub blur_passes: u32,
    /// 降采样链
    pub downsample_chain: Vec<TextureHandle>,
}

impl BloomPass {
    pub fn new(threshold: f32, intensity: f32, blur_passes: u32) -> Self {
        Self {
            threshold,
            intensity,
            blur_passes,
            downsample_chain: Vec::new(),
        }
    }

    /// 提取亮区
    pub fn extract_bright(&self, color: Vec3) -> Vec3 {
        let luminance = color.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        if luminance > self.threshold {
            color * ((luminance - self.threshold) / luminance)
        } else {
            Vec3::ZERO
        }
    }

    /// 高斯模糊权重
    pub fn gaussian_weight(&self, offset: f32, sigma: f32) -> f32 {
        let two_sigma_sq = 2.0 * sigma * sigma;
        (-(offset * offset) / two_sigma_sq).exp() / (std::f32::consts::PI * two_sigma_sq).sqrt()
    }

    /// 创建降采样链
    pub fn create_downsample_chain(&mut self, _base_resolution: u32, levels: u32) {
        self.downsample_chain.clear();
        for i in 0..levels {
            self.downsample_chain.push((i + 1) as u64);
        }
    }

    /// 获取降采样级别数
    pub fn downsample_levels(&self) -> usize {
        self.downsample_chain.len()
    }
}

/// HDR渲染配置
#[derive(Debug, Clone)]
pub struct HDRConfig {
    /// 是否启用HDR
    pub enabled: bool,
    /// 自动曝光
    pub auto_exposure: bool,
    /// 手动曝光值
    pub exposure: f32,
    /// 曝光适应速度
    pub adaptation_speed: f32,
    /// 最小曝光
    pub min_exposure: f32,
    /// 最大曝光
    pub max_exposure: f32,
}

impl HDRConfig {
    pub fn new() -> Self {
        Self {
            enabled: true,
            auto_exposure: true,
            exposure: 1.0,
            adaptation_speed: 1.0,
            min_exposure: 0.1,
            max_exposure: 10.0,
        }
    }

    /// 计算自动曝光
    pub fn compute_auto_exposure(&self, average_luminance: f32, delta_time: f32) -> f32 {
        let target_exposure = 1.0 / (average_luminance + 0.001);
        let clamped = target_exposure.clamp(self.min_exposure, self.max_exposure);

        // 平滑过渡
        let t = 1.0 - (-delta_time * self.adaptation_speed).exp();
        self.exposure + (clamped - self.exposure) * t
    }
}

impl Default for HDRConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// 后处理管线
#[derive(Debug)]
pub struct PostProcessPipeline {
    /// HDR配置
    pub hdr_config: HDRConfig,
    /// 色调映射器
    pub tonemapper: Tonemapper,
    /// Bloom效果
    pub bloom: Option<BloomPass>,
    /// SSAO效果
    pub ssao: Option<SSAOPass>,
    /// TAA效果
    pub taa: Option<TAAPass>,
    /// HDR渲染目标
    pub hdr_target: TextureHandle,
    /// LDR渲染目标
    pub ldr_target: TextureHandle,
}

impl PostProcessPipeline {
    pub fn new() -> Self {
        Self {
            hdr_config: HDRConfig::new(),
            tonemapper: Tonemapper::new(TonemapOperator::ACES),
            bloom: None,
            ssao: None,
            taa: None,
            hdr_target: 1,
            ldr_target: 2,
        }
    }

    /// 启用Bloom
    pub fn enable_bloom(&mut self, threshold: f32, intensity: f32) {
        self.bloom = Some(BloomPass::new(threshold, intensity, 5));
    }

    /// 启用SSAO
    pub fn enable_ssao(&mut self, sample_count: u32, radius: f32) {
        self.ssao = Some(SSAOPass::new(sample_count, radius));
    }

    /// 启用TAA
    pub fn enable_taa(&mut self) {
        self.taa = Some(TAAPass::new());
    }

    /// 获取启用的效果数量
    pub fn enabled_effects_count(&self) -> usize {
        let mut count = 0;
        if self.bloom.is_some() {
            count += 1;
        }
        if self.ssao.is_some() {
            count += 1;
        }
        if self.taa.is_some() {
            count += 1;
        }
        count
    }
}

impl Default for PostProcessPipeline {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;

#[path = "advanced_post_processing/tonemapping.rs"]
mod tonemapping;
pub use tonemapping::TonemapOperator;
pub use tonemapping::Tonemapper;
#[path = "advanced_post_processing/ambient_occlusion.rs"]
mod ambient_occlusion;
pub use ambient_occlusion::SSAOPass;
#[path = "advanced_post_processing/temporal.rs"]
mod temporal;
pub use temporal::TAAPass;
