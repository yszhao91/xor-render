//! 有限屏幕空间遮蔽；只调制间接光，默认关闭，无时域历史。
use serde::{Deserialize, Serialize};

/// 关闭或有限空间SSAO；不是全场景光线遮蔽。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenAoMode {
    #[default]
    Disabled,
    Ssao,
}
impl ScreenAoMode {
    /// 项目设置与运行包使用的规范名字。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "Disabled",
            Self::Ssao => "Ssao",
        }
    }
}
impl std::str::FromStr for ScreenAoMode {
    type Err = &'static str;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Disabled" => Ok(Self::Disabled),
            "Ssao" => Ok(Self::Ssao),
            _ => Err("屏幕空间遮蔽模式只能为Disabled或Ssao"),
        }
    }
}
/// 半径和偏置使用同一场景世界单位；强度只控制间接光可见性。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScreenAoSettings {
    pub radius: f32,
    pub intensity: f32,
    pub bias: f32,
}
impl Default for ScreenAoSettings {
    fn default() -> Self {
        Self {
            radius: 0.5,
            intensity: 1.0,
            bias: 0.02,
        }
    }
}
impl ScreenAoSettings {
    /// 休眠预设同样严格验证，不通过clamp吞掉作者错误。
    pub fn validate(self) -> Result<(), &'static str> {
        Self::validate_values(self.values().map(f64::from))
    }
    /// 在缩窄前验证原f64值，避免边界舍入变成合法输入。
    pub fn from_f64(values: [f64; 3]) -> Result<Self, &'static str> {
        Self::validate_values(values)?;
        let [radius, intensity, bias] = values.map(|v| v as f32);
        let out = Self {
            radius,
            intensity,
            bias,
        };
        out.validate()?;
        Ok(out)
    }
    /// 原项目与运行包的固定字段顺序。
    pub const fn values(self) -> [f32; 3] {
        [self.radius, self.intensity, self.bias]
    }
    fn validate_values([radius, intensity, bias]: [f64; 3]) -> Result<(), &'static str> {
        if !radius.is_finite() || radius <= 0.0 || radius > f64::from(f32::MAX) {
            return Err("SSAO半径必须是可表示的有限正值");
        }
        if !intensity.is_finite() || !(0.0..=4.0).contains(&intensity) {
            return Err("SSAO强度必须在0到4之间");
        }
        if !bias.is_finite() || bias < 0.0 || bias > radius {
            return Err("SSAO偏置必须有限且在0到半径之间");
        }
        Ok(())
    }
}
