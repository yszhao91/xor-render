//! 原主着色数据的有限调试视图；不是额外renderer或成本热力图。
use serde::{Deserialize, Serialize};

/// 只改变Scene/Game内容；精密CAD仍保持Lit。数据值不经过曝光和色调映射。
#[repr(u32)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DebugViewMode {
    /// 原真实照明、后处理和时序策略。
    #[default]
    Lit = 0,
    /// 实际片元Reverse-Z：近面1，远面和未覆盖背景0；不是世界距离。
    Depth = 1,
    /// 实际采样法线的世界方向，线性显示0.5*N+0.5。
    WorldNormal = 2,
    /// 作者、实例Tint与真实base纹理的PBR反射率乘积，限制到`[0,1]`。
    Albedo = 3,
    /// 作者metallic乘真实B通道，限制到`[0,1]`。
    Metallic = 4,
    /// 作者roughness乘真实G通道，限制到`[0,1]`；不含AA追加方差。
    Roughness = 5,
    /// 材质AO与已启用屏幕AO的实际间接光可见性；0遮蔽、1无遮挡。
    IndirectAo = 6,
}
impl DebugViewMode {
    /// 唯一规范目录顺序也用于项目设置；旧缺省始终Lit。
    pub const ALL: [Self; 7] = [
        Self::Lit,
        Self::Depth,
        Self::WorldNormal,
        Self::Albedo,
        Self::Metallic,
        Self::Roughness,
        Self::IndirectAo,
    ];
    /// 运行包及真实GPU参数编号；未知值不能默认为Lit。
    pub const fn from_u32(value: u32) -> Result<Self, &'static str> {
        match value {
            0 => Ok(Self::Lit),
            1 => Ok(Self::Depth),
            2 => Ok(Self::WorldNormal),
            3 => Ok(Self::Albedo),
            4 => Ok(Self::Metallic),
            5 => Ok(Self::Roughness),
            6 => Ok(Self::IndirectAo),
            _ => Err("未知渲染调试视图"),
        }
    }
    /// GUI、CLI和序列化使用同一名称，不接受大小写别名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lit => "Lit",
            Self::Depth => "Depth",
            Self::WorldNormal => "WorldNormal",
            Self::Albedo => "Albedo",
            Self::Metallic => "Metallic",
            Self::Roughness => "Roughness",
            Self::IndirectAo => "IndirectAo",
        }
    }
}
impl std::str::FromStr for DebugViewMode {
    type Err = &'static str;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|v| v.as_str() == value)
            .ok_or("未知渲染调试视图")
    }
}
