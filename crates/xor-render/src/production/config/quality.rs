//! 原方向阴影质量与色调映射预设。
/// 阴影质量预设。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowQuality {
    Disabled,
    Low,
    Medium,
    High,
}

impl ShadowQuality {
    /// 返回方向光阴影图分辨率；零禁用阴影Pass，固定采样布局保留1×1回退。
    pub const fn resolution(self) -> u32 {
        match self {
            Self::Disabled => 0,
            Self::Low => 1_024,
            Self::Medium => 2_048,
            Self::High => 4_096,
        }
    }
}

/// 生产管线使用的色调映射算子。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TonemapOperator {
    Aces = 0,
    Reinhard = 1,
    /// 仅曝光和显示域裁切，用于参考色和直射光校准。
    Linear = 2,
    /// Khronos PBR Neutral，保留彩色材料的色相并压缩高光。
    PbrNeutral = 3,
}
