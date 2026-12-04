//! 原所有者的settings职责；复用同一模型和执行合同。

/// 散射系数
#[derive(Debug, Clone, Copy)]
pub struct ScatteringCoefficients {
    /// 散射系数
    pub scattering: f32,
    /// 吸收系数
    pub absorption: f32,
    /// 消光系数（散射+吸收）
    pub extinction: f32,
    /// 相位函数参数（各向异性）
    pub anisotropy: f32,
}

impl ScatteringCoefficients {
    pub fn new(scattering: f32, absorption: f32, anisotropy: f32) -> Self {
        Self {
            scattering,
            absorption,
            extinction: scattering + absorption,
            anisotropy: anisotropy.clamp(-1.0, 1.0),
        }
    }

    /// 计算Henyey-Greenstein相位函数
    pub fn phase_function(&self, cos_theta: f32) -> f32 {
        let g = self.anisotropy;
        let g2 = g * g;
        let denom = 1.0 + g2 - 2.0 * g * cos_theta;
        (1.0 - g2) / (4.0 * std::f32::consts::PI * denom.powf(1.5))
    }
}

impl Default for ScatteringCoefficients {
    fn default() -> Self {
        Self::new(0.1, 0.01, 0.3)
    }
}

/// 光线步进参数
#[derive(Debug, Clone, Copy)]
pub struct RayMarchingParams {
    /// 步进次数
    pub step_count: u32,
    /// 最大距离
    pub max_distance: f32,
    /// 抖动强度
    pub jitter_strength: f32,
}

impl RayMarchingParams {
    pub fn new(step_count: u32, max_distance: f32) -> Self {
        Self {
            step_count,
            max_distance,
            jitter_strength: 1.0,
        }
    }

    pub fn step_size(&self) -> f32 {
        self.max_distance / self.step_count as f32
    }
}

impl Default for RayMarchingParams {
    fn default() -> Self {
        Self::new(64, 100.0)
    }
}

/// 体积设置
#[derive(Debug, Clone)]
pub struct VolumeSettings {
    /// 散射系数
    pub coefficients: ScatteringCoefficients,
    /// 光线步进参数
    pub ray_marching: RayMarchingParams,
    /// 密度缩放
    pub density_scale: f32,
    /// 是否启用阴影
    pub enable_shadows: bool,
    /// 降采样因子
    pub downsample_factor: u32,
}

impl VolumeSettings {
    pub fn new() -> Self {
        Self {
            coefficients: ScatteringCoefficients::default(),
            ray_marching: RayMarchingParams::default(),
            density_scale: 1.0,
            enable_shadows: true,
            downsample_factor: 2,
        }
    }

    pub fn with_coefficients(mut self, coefficients: ScatteringCoefficients) -> Self {
        self.coefficients = coefficients;
        self
    }

    pub fn with_ray_marching(mut self, params: RayMarchingParams) -> Self {
        self.ray_marching = params;
        self
    }

    pub fn with_density_scale(mut self, scale: f32) -> Self {
        self.density_scale = scale.max(0.0);
        self
    }
}

impl Default for VolumeSettings {
    fn default() -> Self {
        Self::new()
    }
}
