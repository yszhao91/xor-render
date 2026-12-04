//! 原所有者的configuration职责；复用同一模型和执行合同。

/// 中文说明：体积光类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumetricLightType {
    /// 定向光体积光（平行光束）
    Directional,
    /// 点光源体积光（球形光晕）
    Point,
    /// 聚光灯体积光（锥形光束）
    Spot,
}

/// 中文说明：体积光配置
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumetricLightConfig {
    /// 采样步数（越高质量越好，性能越低）
    pub num_samples: u32,
    /// 散射系数（控制光线在介质中的散射强度）
    pub scattering: f32,
    /// 衰减系数（控制光线在介质中的衰减速度）
    pub attenuation: f32,
    /// 密度（控制体积光的浓度）
    pub density: f32,
    /// 最大距离（Ray Marching的最大步进距离）
    pub max_distance: f32,
}

impl VolumetricLightConfig {
    /// 创建默认配置
    pub fn new() -> Self {
        Self {
            num_samples: 32,
            scattering: 0.5,
            attenuation: 0.1,
            density: 1.0,
            max_distance: 100.0,
        }
    }

    /// 高质量配置（更多采样步数）
    pub fn high_quality() -> Self {
        Self {
            num_samples: 64,
            scattering: 0.5,
            attenuation: 0.1,
            density: 1.0,
            max_distance: 100.0,
        }
    }

    /// 低质量配置（更少采样步数，适合移动平台）
    pub fn low_quality() -> Self {
        Self {
            num_samples: 16,
            scattering: 0.5,
            attenuation: 0.1,
            density: 1.0,
            max_distance: 50.0,
        }
    }

    /// 设置采样步数
    pub fn with_samples(mut self, num_samples: u32) -> Self {
        self.num_samples = num_samples.max(1);
        self
    }

    /// 设置散射系数
    pub fn with_scattering(mut self, scattering: f32) -> Self {
        self.scattering = scattering.max(0.0);
        self
    }

    /// 设置衰减系数
    pub fn with_attenuation(mut self, attenuation: f32) -> Self {
        self.attenuation = attenuation.max(0.0);
        self
    }

    /// 设置密度
    pub fn with_density(mut self, density: f32) -> Self {
        self.density = density.max(0.0);
        self
    }

    /// 设置最大距离
    pub fn with_max_distance(mut self, max_distance: f32) -> Self {
        self.max_distance = max_distance.max(0.1);
        self
    }
}

impl Default for VolumetricLightConfig {
    fn default() -> Self {
        Self::new()
    }
}
