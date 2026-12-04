//! 图像视图资格只依赖描述，不把CPU上传数据或Scene附件所有权混入数学核。
use super::super::{types::*, ComputeError as E};
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct TextureDescriptor {
    pub dimension: ComputeTextureDimension,
    pub format: ComputeTextureFormat,
    pub extent: [u32; 3],
    pub mip_count: u32,
    pub features: wgpu::TextureFormatFeatures,
    pub usage: wgpu::TextureUsages,
}
impl TextureDescriptor {
    /// 实际附件在BG创建时复核，不以计划描述冒充真实usage或sample count。
    pub(in crate::canvas_wgpu) fn matches(&self, texture: &wgpu::Texture) -> Result<(), E> {
        let expected_dimension = match self.dimension {
            ComputeTextureDimension::D2 => wgpu::TextureDimension::D2,
            ComputeTextureDimension::D3 => wgpu::TextureDimension::D3,
        };
        if texture.dimension() != expected_dimension
            || texture.format() != self.format.gpu()
            || [
                texture.width(),
                texture.height(),
                texture.depth_or_array_layers(),
            ] != self.extent
            || texture.mip_level_count() != self.mip_count
            || texture.sample_count() != 1
            || !texture.usage().contains(self.usage)
        {
            return Err(E::Invalid(
                "实际借用附件与同次已准入描述/usage不一致".into(),
            ));
        }
        Ok(())
    }
}
impl super::TextureShape {
    pub(in crate::canvas_wgpu::compute) fn descriptor(&self) -> TextureDescriptor {
        TextureDescriptor {
            dimension: self.dimension,
            format: self.format,
            extent: self.extent,
            mip_count: self.mips.len() as u32,
            features: self.features,
            // 原上传工厂按实际绑定创建使用位；此处只描述该格式可授权的使用集合。
            usage: self.features.allowed_usages,
        }
    }
}
