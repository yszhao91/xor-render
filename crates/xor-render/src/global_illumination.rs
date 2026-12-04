use xor_math::Vec3;

/// 全局光照系统
pub struct GlobalIllumination {
    /// SSAO配置
    pub ssao: SsaoConfig,
    /// 光照探针
    pub light_probes: Vec<LightProbe>,
    /// 反射探针
    pub reflection_probes: Vec<ReflectionProbe>,
}

/// SSAO配置
#[derive(Debug, Clone)]
pub struct SsaoConfig {
    /// 采样半径
    pub radius: f32,
    /// 采样核心大小
    pub kernel_size: usize,
    /// 强度
    pub intensity: f32,
    /// 偏移
    pub bias: f32,
}

/// 光照探针
#[derive(Debug, Clone)]
pub struct LightProbe {
    /// 位置
    pub position: Vec3,
    /// 球谐系数（9个系数，RGB三通道）
    pub sh_coefficients: [Vec3; 9],
    /// 影响半径
    pub radius: f32,
}

/// 反射探针
#[derive(Debug, Clone)]
pub struct ReflectionProbe {
    /// 位置
    pub position: Vec3,
    /// 包围盒大小
    pub box_size: Vec3,
    /// Cubemap ID（实际渲染中会是纹理句柄）
    pub cubemap_id: u32,
    /// 影响半径
    pub radius: f32,
}

impl Default for SsaoConfig {
    fn default() -> Self {
        Self {
            radius: 0.5,
            kernel_size: 64,
            intensity: 1.0,
            bias: 0.025,
        }
    }
}

impl GlobalIllumination {
    /// 创建新的全局光照系统
    pub fn new() -> Self {
        Self {
            ssao: SsaoConfig::default(),
            light_probes: Vec::new(),
            reflection_probes: Vec::new(),
        }
    }

    /// 添加光照探针
    pub fn add_light_probe(&mut self, probe: LightProbe) {
        self.light_probes.push(probe);
    }

    /// 添加反射探针
    pub fn add_reflection_probe(&mut self, probe: ReflectionProbe) {
        self.reflection_probes.push(probe);
    }

    /// 计算SSAO采样核心
    pub fn generate_ssao_kernel(&self) -> Vec<Vec3> {
        use rand::RngExt;
        let mut rng = rand::rng();
        let mut kernel = Vec::with_capacity(self.ssao.kernel_size);

        for i in 0..self.ssao.kernel_size {
            let mut sample = Vec3::new(
                rng.random_range(-1.0..1.0),
                rng.random_range(-1.0..1.0),
                rng.random_range(0.0..1.0),
            );
            sample = sample.normalize();

            // 缩放因子：靠近原点的样本更密集
            let scale = i as f32 / self.ssao.kernel_size as f32;
            let scale = 0.1 + scale * scale * 0.9;
            sample *= scale;

            kernel.push(sample);
        }

        kernel
    }

    /// 在指定位置采样光照探针
    pub fn sample_light_probes(&self, position: Vec3) -> Vec3 {
        if self.light_probes.is_empty() {
            return Vec3::ZERO;
        }

        let mut total_weight = 0.0;
        let mut result = Vec3::ZERO;

        for probe in &self.light_probes {
            let distance = (position - probe.position).length();
            if distance < probe.radius {
                let weight = 1.0 - (distance / probe.radius);
                // 使用第一个球谐系数（环境光）
                result += probe.sh_coefficients[0] * weight;
                total_weight += weight;
            }
        }

        if total_weight > 0.0 {
            result / total_weight
        } else {
            Vec3::ZERO
        }
    }

    /// 查找最近的反射探针
    pub fn find_nearest_reflection_probe(&self, position: Vec3) -> Option<&ReflectionProbe> {
        self.reflection_probes
            .iter()
            .filter(|probe| {
                let distance = (position - probe.position).length();
                distance < probe.radius
            })
            .min_by(|a, b| {
                let dist_a = (position - a.position).length();
                let dist_b = (position - b.position).length();
                dist_a.partial_cmp(&dist_b).unwrap()
            })
    }
}

impl Default for GlobalIllumination {
    fn default() -> Self {
        Self::new()
    }
}

impl LightProbe {
    /// 创建新的光照探针
    pub fn new(position: Vec3, radius: f32) -> Self {
        Self {
            position,
            sh_coefficients: [Vec3::ZERO; 9],
            radius,
        }
    }

    /// 设置球谐系数
    pub fn set_sh_coefficient(&mut self, index: usize, value: Vec3) {
        if index < 9 {
            self.sh_coefficients[index] = value;
        }
    }

    /// 从环境光设置（简化版）
    pub fn from_ambient_color(position: Vec3, radius: f32, color: Vec3) -> Self {
        let mut probe = Self::new(position, radius);
        // 第一个系数是环境光
        probe.sh_coefficients[0] = color;
        probe
    }
}

impl ReflectionProbe {
    /// 创建新的反射探针
    pub fn new(position: Vec3, box_size: Vec3, radius: f32) -> Self {
        Self {
            position,
            box_size,
            cubemap_id: 0,
            radius,
        }
    }

    /// 设置Cubemap ID
    pub fn set_cubemap(&mut self, cubemap_id: u32) {
        self.cubemap_id = cubemap_id;
    }

    /// 检查点是否在探针影响范围内
    pub fn contains_point(&self, point: Vec3) -> bool {
        let distance = (point - self.position).length();
        distance < self.radius
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_global_illumination_creation() {
        let gi = GlobalIllumination::new();
        assert_eq!(gi.light_probes.len(), 0);
        assert_eq!(gi.reflection_probes.len(), 0);
        assert_eq!(gi.ssao.kernel_size, 64);
    }

    #[test]
    fn test_ssao_config_default() {
        let config = SsaoConfig::default();
        assert_eq!(config.radius, 0.5);
        assert_eq!(config.kernel_size, 64);
        assert_eq!(config.intensity, 1.0);
        assert_eq!(config.bias, 0.025);
    }

    #[test]
    fn test_generate_ssao_kernel() {
        let gi = GlobalIllumination::new();
        let kernel = gi.generate_ssao_kernel();
        assert_eq!(kernel.len(), 64);

        // 检查所有样本都是归一化的
        for sample in &kernel {
            assert!(sample.length() <= 1.0);
        }
    }

    #[test]
    fn test_add_light_probe() {
        let mut gi = GlobalIllumination::new();
        let probe = LightProbe::new(Vec3::ZERO, 10.0);
        gi.add_light_probe(probe);
        assert_eq!(gi.light_probes.len(), 1);
    }

    #[test]
    fn test_add_reflection_probe() {
        let mut gi = GlobalIllumination::new();
        let probe = ReflectionProbe::new(Vec3::ZERO, Vec3::ONE, 10.0);
        gi.add_reflection_probe(probe);
        assert_eq!(gi.reflection_probes.len(), 1);
    }

    #[test]
    fn test_light_probe_from_ambient() {
        let probe = LightProbe::from_ambient_color(
            Vec3::new(0.0, 5.0, 0.0),
            10.0,
            Vec3::new(0.5, 0.5, 0.5),
        );
        assert_eq!(probe.position, Vec3::new(0.0, 5.0, 0.0));
        assert_eq!(probe.radius, 10.0);
        assert_eq!(probe.sh_coefficients[0], Vec3::new(0.5, 0.5, 0.5));
    }

    #[test]
    fn test_sample_light_probes_empty() {
        let gi = GlobalIllumination::new();
        let result = gi.sample_light_probes(Vec3::ZERO);
        assert_eq!(result, Vec3::ZERO);
    }

    #[test]
    fn test_sample_light_probes_single() {
        let mut gi = GlobalIllumination::new();
        let probe = LightProbe::from_ambient_color(Vec3::ZERO, 10.0, Vec3::new(1.0, 1.0, 1.0));
        gi.add_light_probe(probe);

        let result = gi.sample_light_probes(Vec3::new(0.0, 0.0, 0.0));
        assert!(result.length() > 0.0);
    }

    #[test]
    fn test_find_nearest_reflection_probe() {
        let mut gi = GlobalIllumination::new();
        let probe1 = ReflectionProbe::new(Vec3::new(0.0, 0.0, 0.0), Vec3::ONE, 10.0);
        let probe2 = ReflectionProbe::new(Vec3::new(20.0, 0.0, 0.0), Vec3::ONE, 10.0);
        gi.add_reflection_probe(probe1);
        gi.add_reflection_probe(probe2);

        let nearest = gi.find_nearest_reflection_probe(Vec3::new(1.0, 0.0, 0.0));
        assert!(nearest.is_some());
        assert_eq!(nearest.unwrap().position, Vec3::new(0.0, 0.0, 0.0));
    }

    #[test]
    fn test_reflection_probe_contains_point() {
        let probe = ReflectionProbe::new(Vec3::ZERO, Vec3::ONE * 10.0, 15.0);
        assert!(probe.contains_point(Vec3::new(5.0, 0.0, 0.0)));
        assert!(!probe.contains_point(Vec3::new(20.0, 0.0, 0.0)));
    }
}
