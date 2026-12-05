/// 中文说明：纹理格式枚举
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextureFormat {
    /// RGBA 8-bit 无符号归一化
    #[default]
    Rgba8Unorm,
    /// RGBA 8-bit sRGB
    Rgba8UnormSrgb,
    /// RGBA 16-bit 浮点
    Rgba16Float,
    /// RGBA 32-bit 浮点
    Rgba32Float,
    /// 深度 24-bit + 模板 8-bit
    Depth24PlusStencil8,
    /// 深度 32-bit 浮点
    Depth32Float,
    /// R 8-bit 无符号归一化
    R8Unorm,
    /// RG 8-bit 无符号归一化
    Rg8Unorm,
}

/// 中文说明：纹理用途标志位
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureUsage {
    bits: u32,
}

impl TextureUsage {
    pub const NONE: Self = Self { bits: 0 };
    pub const COPY_SRC: Self = Self { bits: 1 << 0 };
    pub const COPY_DST: Self = Self { bits: 1 << 1 };
    pub const SAMPLED: Self = Self { bits: 1 << 2 };
    pub const STORAGE: Self = Self { bits: 1 << 3 };
    pub const RENDER_TARGET: Self = Self { bits: 1 << 4 };

    pub fn contains(&self, other: Self) -> bool {
        (self.bits & other.bits) == other.bits
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            bits: self.bits | other.bits,
        }
    }
}

impl Default for TextureUsage {
    fn default() -> Self {
        Self::SAMPLED
    }
}

/// 中文说明：纹理过滤模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    Nearest,
    Linear,
}

/// 中文说明：纹理寻址模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressMode {
    ClampToEdge,
    Repeat,
    MirrorRepeat,
}

/// 中文说明：采样器描述符
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SamplerDescriptor {
    pub mag_filter: FilterMode,
    pub min_filter: FilterMode,
    pub mipmap_filter: FilterMode,
    pub address_mode_u: AddressMode,
    pub address_mode_v: AddressMode,
    pub address_mode_w: AddressMode,
    pub max_anisotropy: u8,
}

impl SamplerDescriptor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn linear() -> Self {
        Self {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            ..Default::default()
        }
    }

    pub fn nearest() -> Self {
        Self {
            mag_filter: FilterMode::Nearest,
            min_filter: FilterMode::Nearest,
            mipmap_filter: FilterMode::Nearest,
            ..Default::default()
        }
    }

    pub fn with_address_mode(mut self, mode: AddressMode) -> Self {
        self.address_mode_u = mode;
        self.address_mode_v = mode;
        self.address_mode_w = mode;
        self
    }

    pub fn with_anisotropy(mut self, max: u8) -> Self {
        self.max_anisotropy = max;
        self
    }
}

impl Default for SamplerDescriptor {
    fn default() -> Self {
        Self {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            address_mode_w: AddressMode::ClampToEdge,
            max_anisotropy: 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_texture_format_default() {
        assert_eq!(TextureFormat::default(), TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn test_texture_usage_flags() {
        let usage = TextureUsage::SAMPLED.union(TextureUsage::RENDER_TARGET);
        assert!(usage.contains(TextureUsage::SAMPLED));
        assert!(usage.contains(TextureUsage::RENDER_TARGET));
        assert!(!usage.contains(TextureUsage::STORAGE));
    }

    #[test]
    fn test_sampler_descriptor_linear() {
        let sampler = SamplerDescriptor::linear();
        assert_eq!(sampler.mag_filter, FilterMode::Linear);
        assert_eq!(sampler.min_filter, FilterMode::Linear);
        assert_eq!(sampler.mipmap_filter, FilterMode::Linear);
    }

    #[test]
    fn test_sampler_descriptor_nearest() {
        let sampler = SamplerDescriptor::nearest();
        assert_eq!(sampler.mag_filter, FilterMode::Nearest);
        assert_eq!(sampler.min_filter, FilterMode::Nearest);
    }

    #[test]
    fn test_sampler_descriptor_builder() {
        let sampler = SamplerDescriptor::linear()
            .with_address_mode(AddressMode::Repeat)
            .with_anisotropy(16);
        assert_eq!(sampler.address_mode_u, AddressMode::Repeat);
        assert_eq!(sampler.address_mode_v, AddressMode::Repeat);
        assert_eq!(sampler.max_anisotropy, 16);
    }
}
