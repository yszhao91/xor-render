//! 方向级联阴影的唯一作者配置；后端与产品消费同份严格合同。
mod settings;
pub use settings::{ShadowCascadeSettings, ShadowCascadeSettingsError};

/// Single保留旧投影；两种显式级联采用每层独立深度图。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DirectionalShadowMode {
    #[default]
    Single,
    Cascades2,
    Cascades4,
}
impl DirectionalShadowMode {
    /// 返回作者请求层数；禁用阴影的有效层数由Production配置决定。
    pub const fn cascade_count(self) -> u32 {
        match self {
            Self::Single => 1,
            Self::Cascades2 => 2,
            Self::Cascades4 => 4,
        }
    }
    /// GUI/CLI/AI的规范值，不含别名或隐式降级。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Single => "Single",
            Self::Cascades2 => "Cascades2",
            Self::Cascades4 => "Cascades4",
        }
    }
}
impl std::str::FromStr for DirectionalShadowMode {
    type Err = ShadowCascadeSettingsError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Single" => Ok(Self::Single),
            "Cascades2" => Ok(Self::Cascades2),
            "Cascades4" => Ok(Self::Cascades4),
            _ => Err(ShadowCascadeSettingsError {
                field: "directional_shadow_mode",
                reason: "模式只能为Single/Cascades2/Cascades4",
            }),
        }
    }
}
#[cfg(test)]
mod tests;
