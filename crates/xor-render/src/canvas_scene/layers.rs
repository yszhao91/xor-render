//! 可见性与光照筛选共用精确32位值类型，各字段独立表达所属层和掩码。

/// 可序列化的32位渲染层集合；零表示空集，最高位同样有效。
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct CanvasLayerMask(u32);

impl CanvasLayerMask {
    pub const NONE: Self = Self(0);
    pub const DEFAULT_OBJECT: Self = Self(1);
    pub const ALL: Self = Self(u32::MAX);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }
    pub const fn bits(self) -> u32 {
        self.0
    }
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
    pub const fn default_object() -> Self {
        Self::DEFAULT_OBJECT
    }
    pub const fn default_camera() -> Self {
        Self::ALL
    }
    /// 旧灯影响全部光照所属层，不继承相机可见掩码。
    pub const fn default_light() -> Self {
        Self::ALL
    }
}

#[cfg(test)]
mod tests;
