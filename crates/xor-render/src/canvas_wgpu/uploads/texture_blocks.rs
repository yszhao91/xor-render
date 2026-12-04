//! 仅三种已支持布局的块数学；BC7不是每像素一字节。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu) struct TextureBlockLayout {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) bytes: u64,
}
impl TextureBlockLayout {
    pub(in crate::canvas_wgpu) fn for_format(format: wgpu::TextureFormat) -> Option<Self> {
        let (width, height, bytes) = match format {
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => (1, 1, 4),
            wgpu::TextureFormat::Rgba16Float => (1, 1, 8),
            wgpu::TextureFormat::Rgba32Float => (1, 1, 16),
            wgpu::TextureFormat::Bc7RgbaUnorm | wgpu::TextureFormat::Bc7RgbaUnormSrgb => (4, 4, 16),
            _ => return None,
        };
        Some(Self {
            width,
            height,
            bytes,
        })
    }
    pub(in crate::canvas_wgpu) fn row_bytes(self, extent: [u32; 2]) -> Option<u64> {
        u64::from(extent[0].div_ceil(self.width)).checked_mul(self.bytes)
    }
    pub(in crate::canvas_wgpu) fn rows(self, extent: [u32; 2]) -> u32 {
        extent[1].div_ceil(self.height)
    }
    pub(in crate::canvas_wgpu) fn logical_bytes(self, extent: [u32; 2]) -> Option<u64> {
        self.row_bytes(extent)?
            .checked_mul(u64::from(self.rows(extent)))
    }
    pub(in crate::canvas_wgpu) fn physical_extent(self, extent: [u32; 2]) -> Option<[u32; 2]> {
        Some([
            extent[0].div_ceil(self.width).checked_mul(self.width)?,
            extent[1].div_ceil(self.height).checked_mul(self.height)?,
        ])
    }
}
