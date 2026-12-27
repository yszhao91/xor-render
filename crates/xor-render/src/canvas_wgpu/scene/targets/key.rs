//! 真实Texture描述是复用合同；标签和图中的逻辑角色不能代替描述匹配。
use crate::canvas_wgpu::CanvasRenderError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::canvas_wgpu) struct AttachmentKey {
    pub extent: [u32; 3],
    pub format: wgpu::TextureFormat,
    pub sample_count: u32,
    pub mip_count: u32,
    pub dimension: wgpu::TextureDimension,
    pub usage: wgpu::TextureUsages,
    pub view_formats: &'static [wgpu::TextureFormat],
}

impl AttachmentKey {
    pub(in crate::canvas_wgpu) fn d2(
        extent: [u32; 2],
        format: wgpu::TextureFormat,
        sample_count: u32,
        usage: wgpu::TextureUsages,
    ) -> Self {
        Self {
            extent: [extent[0], extent[1], 1],
            format,
            sample_count,
            mip_count: 1,
            dimension: wgpu::TextureDimension::D2,
            usage,
            view_formats: &[],
        }
    }

    /// 当前池只接有界未压缩单mip附件；费用是描述字节，不是驱动VRAM。
    pub(in crate::canvas_wgpu) fn logical_bytes(self) -> Result<u64, CanvasRenderError> {
        let texel = match self.format {
            wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rg32Uint => 8,
            wgpu::TextureFormat::Rgba32Float => 16,
            wgpu::TextureFormat::R8Unorm => 1,
            wgpu::TextureFormat::Depth32Float
            | wgpu::TextureFormat::Rgba8Unorm
            | wgpu::TextureFormat::R32Float
            | wgpu::TextureFormat::R32Uint
            | wgpu::TextureFormat::Rg16Uint => 4,
            _ => unreachable!("附件纯计划只使用冻结的未压缩格式"),
        };
        self.extent
            .into_iter()
            .map(u64::from)
            .chain([texel, u64::from(self.sample_count)])
            .try_fold(1u64, |a, b| a.checked_mul(b))
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)
    }

    pub(super) fn create(self, device: &wgpu::Device, label: &str) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: self.extent[0],
                height: self.extent[1],
                depth_or_array_layers: self.extent[2],
            },
            mip_level_count: self.mip_count,
            sample_count: self.sample_count,
            dimension: self.dimension,
            format: self.format,
            usage: self.usage,
            view_formats: self.view_formats,
        })
    }
}
