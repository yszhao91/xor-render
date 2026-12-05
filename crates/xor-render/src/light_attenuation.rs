/// 光照衰减系统
///
/// 实现物理正确的光照衰减函数
use xor_math::Vec3;

/// 光照衰减模型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AttenuationModel {
    /// 无衰减（方向光）
    None,
    /// 线性衰减
    Linear,
    /// 平方反比衰减（物理正确）
    InverseSquare,
    /// 自定义衰减（常数、线性、二次项）
    Custom {
        constant: f32,
        linear: f32,
        quadratic: f32,
    },
}

/// 光照衰减计算器
#[derive(Debug, Clone)]
pub struct LightAttenuation {
    /// 衰减模型
    model: AttenuationModel,
    /// 光照范围
    range: f32,
}

impl LightAttenuation {
    /// 创建新的衰减计算器
    pub fn new(model: AttenuationModel, range: f32) -> Self {
        Self { model, range }
    }

    /// 创建无衰减（方向光）
    pub fn none() -> Self {
        Self {
            model: AttenuationModel::None,
            range: f32::INFINITY,
        }
    }

    /// 创建物理正确的平方反比衰减
    pub fn inverse_square(range: f32) -> Self {
        Self {
            model: AttenuationModel::InverseSquare,
            range,
        }
    }

    /// 创建线性衰减
    pub fn linear(range: f32) -> Self {
        Self {
            model: AttenuationModel::Linear,
            range,
        }
    }

    /// 创建自定义衰减
    pub fn custom(constant: f32, linear: f32, quadratic: f32, range: f32) -> Self {
        Self {
            model: AttenuationModel::Custom {
                constant,
                linear,
                quadratic,
            },
            range,
        }
    }

    /// 计算衰减因子
    pub fn calculate(&self, distance: f32) -> f32 {
        if distance > self.range {
            return 0.0;
        }

        match self.model {
            AttenuationModel::None => 1.0,
            AttenuationModel::Linear => (1.0 - distance / self.range).max(0.0),
            AttenuationModel::InverseSquare => {
                let d = distance.max(0.01); // 避免除零
                let attenuation = 1.0 / (d * d);

                // 应用范围限制的平滑过渡
                let fade = (1.0 - (distance / self.range).powi(4)).max(0.0);
                attenuation * fade
            }
            AttenuationModel::Custom {
                constant,
                linear,
                quadratic,
            } => {
                let d = distance.max(0.01);
                1.0 / (constant + linear * d + quadratic * d * d)
            }
        }
    }

    /// 计算从光源到点的衰减
    pub fn calculate_from_light(&self, light_pos: Vec3, point: Vec3) -> f32 {
        let distance = light_pos.distance(point);
        self.calculate(distance)
    }

    /// 获取光照范围
    pub fn range(&self) -> f32 {
        self.range
    }

    /// 设置光照范围
    pub fn set_range(&mut self, range: f32) {
        self.range = range;
    }

    /// 获取衰减模型
    pub fn model(&self) -> AttenuationModel {
        self.model
    }
}

/// 光照衰减预设
pub struct AttenuationPresets;

impl AttenuationPresets {
    /// 7 米范围的点光源
    pub fn point_light_7m() -> LightAttenuation {
        LightAttenuation::custom(1.0, 0.7, 1.8, 7.0)
    }

    /// 13 米范围的点光源
    pub fn point_light_13m() -> LightAttenuation {
        LightAttenuation::custom(1.0, 0.35, 0.44, 13.0)
    }

    /// 20 米范围的点光源
    pub fn point_light_20m() -> LightAttenuation {
        LightAttenuation::custom(1.0, 0.22, 0.20, 20.0)
    }

    /// 32 米范围的点光源
    pub fn point_light_32m() -> LightAttenuation {
        LightAttenuation::custom(1.0, 0.14, 0.07, 32.0)
    }

    /// 50 米范围的点光源
    pub fn point_light_50m() -> LightAttenuation {
        LightAttenuation::custom(1.0, 0.09, 0.032, 50.0)
    }

    /// 65 米范围的点光源
    pub fn point_light_65m() -> LightAttenuation {
        LightAttenuation::custom(1.0, 0.07, 0.017, 65.0)
    }

    /// 100 米范围的点光源
    pub fn point_light_100m() -> LightAttenuation {
        LightAttenuation::custom(1.0, 0.045, 0.0075, 100.0)
    }

    /// 物理正确的点光源（平方反比）
    pub fn physically_correct(range: f32) -> LightAttenuation {
        LightAttenuation::inverse_square(range)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_attenuation() {
        let attenuation = LightAttenuation::none();
        assert_eq!(attenuation.calculate(0.0), 1.0);
        assert_eq!(attenuation.calculate(100.0), 1.0);
    }

    #[test]
    fn test_linear_attenuation() {
        let attenuation = LightAttenuation::linear(10.0);
        assert_eq!(attenuation.calculate(0.0), 1.0);
        assert_eq!(attenuation.calculate(5.0), 0.5);
        assert_eq!(attenuation.calculate(10.0), 0.0);
        assert_eq!(attenuation.calculate(15.0), 0.0);
    }

    #[test]
    fn test_inverse_square_attenuation() {
        let attenuation = LightAttenuation::inverse_square(10.0);
        let value_at_1 = attenuation.calculate(1.0);
        let value_at_2 = attenuation.calculate(2.0);

        // 平方反比：距离翻倍，强度变为 1/4
        assert!(value_at_2 < value_at_1 * 0.3);

        // 超出范围应该为 0
        assert_eq!(attenuation.calculate(15.0), 0.0);
    }

    #[test]
    fn test_custom_attenuation() {
        let attenuation = LightAttenuation::custom(1.0, 0.5, 0.1, 20.0);
        let value = attenuation.calculate(5.0);

        // 1 / (1 + 0.5*5 + 0.1*25) = 1 / 6.0 ≈ 0.167
        assert!((value - 0.167).abs() < 0.01);
    }

    #[test]
    fn test_attenuation_from_light() {
        let attenuation = LightAttenuation::linear(10.0);
        let light_pos = Vec3::ZERO;
        let point = Vec3::new(5.0, 0.0, 0.0);

        assert_eq!(attenuation.calculate_from_light(light_pos, point), 0.5);
    }

    #[test]
    fn test_attenuation_presets() {
        let preset_7m = AttenuationPresets::point_light_7m();
        assert_eq!(preset_7m.range(), 7.0);

        let preset_100m = AttenuationPresets::point_light_100m();
        assert_eq!(preset_100m.range(), 100.0);
    }

    #[test]
    fn test_physically_correct_preset() {
        let attenuation = AttenuationPresets::physically_correct(20.0);
        assert_eq!(attenuation.range(), 20.0);

        // 验证平方反比特性
        let value_at_1 = attenuation.calculate(1.0);
        let value_at_2 = attenuation.calculate(2.0);
        assert!(value_at_2 < value_at_1 * 0.3);
    }

    #[test]
    fn test_range_modification() {
        let mut attenuation = LightAttenuation::linear(10.0);
        assert_eq!(attenuation.range(), 10.0);

        attenuation.set_range(20.0);
        assert_eq!(attenuation.range(), 20.0);
    }
}
