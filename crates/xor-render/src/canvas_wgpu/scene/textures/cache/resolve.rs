//! 五槽解析的View与凭证保持同一来源，missing也保留其实际身份。
use super::super::{GpuTexture, TextureBinding, TextureCache, TextureFallback};

impl TextureCache {
    pub(in crate::canvas_wgpu) fn first_source_mip(&self, key: &str) -> Option<u32> {
        self.textures.get(key).map(|t| t.revision.first_source_mip)
    }
    /// 实际缓存来源的常量查询，不在稳定帧重扫作者mips或运行摘要。
    pub(in crate::canvas_wgpu) fn mip_provenance(
        &self,
        key: &str,
    ) -> Option<xor_asset::TextureMipProvenance> {
        self.textures
            .get(key)
            .and_then(|texture| texture.revision.mip_provenance)
    }
    /// 冷提交已发布的真实尾元数据，稳定帧借同一Arc无需扫描资产目录。
    pub(in crate::canvas_wgpu) fn residency_directory(
        &self,
    ) -> &std::sync::Arc<[super::super::TextureResidencyDescriptor]> {
        &self.residency_directory
    }

    pub(in crate::canvas_wgpu::scene) fn binding(
        &self,
        key: Option<&str>,
        fallback: TextureFallback,
    ) -> TextureBinding<'_> {
        let texture = self.resolve(key, fallback);
        TextureBinding {
            view: &texture.view,
            lease: &texture.lease,
            sampling_scale: texture.revision.sampling_scale,
            source_mips: texture.revision.source_mips(),
        }
    }

    fn resolve(&self, key: Option<&str>, fallback: TextureFallback) -> &GpuTexture {
        if let Some(key) = key {
            return self.textures.get(key).unwrap_or(&self.missing);
        }
        match fallback {
            TextureFallback::WhiteSrgb => &self.white_srgb,
            TextureFallback::WhiteLinear => &self.white_linear,
            TextureFallback::FlatNormal => &self.flat_normal,
        }
    }

    /// 固定顺序四分配；测试长持raw句柄时必须同时持对应凭证。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_fallbacks(
        &self,
    ) -> [(
        wgpu::Texture,
        crate::canvas_wgpu::resource_budget::ResourceLease,
    ); 4] {
        [
            &self.white_srgb,
            &self.white_linear,
            &self.flat_normal,
            &self.missing,
        ]
        .map(|texture| (texture.texture.clone(), texture.lease.clone()))
    }
}
