use super::super::types::ComputeTextureFormat as F;
impl F {
    /// 格式字节和类型查询归wgpu原Owner；这里仅枚举语言可接的明确子集。
    pub(in crate::canvas_wgpu::compute) fn gpu(self) -> wgpu::TextureFormat {
        match self {
            Self::R8Unorm => wgpu::TextureFormat::R8Unorm,
            Self::Rgba8Unorm => wgpu::TextureFormat::Rgba8Unorm,
            Self::Rgba8UnormSrgb => wgpu::TextureFormat::Rgba8UnormSrgb,
            Self::Rgba8Uint => wgpu::TextureFormat::Rgba8Uint,
            Self::Rgba8Sint => wgpu::TextureFormat::Rgba8Sint,
            Self::R32Uint => wgpu::TextureFormat::R32Uint,
            Self::R32Sint => wgpu::TextureFormat::R32Sint,
            Self::R32Float => wgpu::TextureFormat::R32Float,
            Self::Rgba32Float => wgpu::TextureFormat::Rgba32Float,
            Self::Rgba32Uint => wgpu::TextureFormat::Rgba32Uint,
            Self::Rgba32Sint => wgpu::TextureFormat::Rgba32Sint,
            Self::Rgba16Float => wgpu::TextureFormat::Rgba16Float,
        }
    }
    pub(in crate::canvas_wgpu::compute) fn storage_name(self) -> Option<&'static str> {
        Some(match self {
            Self::R8Unorm | Self::Rgba8UnormSrgb => return None,
            Self::Rgba8Unorm => "Rgba8Unorm",
            Self::Rgba8Uint => "Rgba8Uint",
            Self::Rgba8Sint => "Rgba8Sint",
            Self::R32Uint => "R32Uint",
            Self::R32Sint => "R32Sint",
            Self::R32Float => "R32Float",
            Self::Rgba32Float => "Rgba32Float",
            Self::Rgba32Uint => "Rgba32Uint",
            Self::Rgba32Sint => "Rgba32Sint",
            Self::Rgba16Float => "Rgba16Float",
        })
    }
    pub(in crate::canvas_wgpu::compute) fn texel_bytes(self) -> u32 {
        self.gpu()
            .block_copy_size(None)
            .expect("首片均为非压缩color格式")
    }
}
