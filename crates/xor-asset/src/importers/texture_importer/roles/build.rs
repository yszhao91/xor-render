//! 已通过整批准入后，主Legacy仍走原Lanczos字节算法；显式角色复用唯一过滤核。
use super::*;
impl TextureImporter {
    pub(in crate::importers::texture_importer) fn role_payload(
        &self,
        rgba: &[u8],
        size: [u32; 2],
        settings: &TextureImportSettings,
        limits: TextureMipBuildLimits,
    ) -> XorResult<TexturePayload> {
        if settings.mip_recipe != TextureMipRecipe::LegacyBytes {
            return self.payload_from_rgba(rgba, size[0], size[1], settings, limits);
        }
        let mut copy = Vec::new();
        copy.try_reserve_exact(rgba.len()).map_err(plan::error)?;
        copy.extend_from_slice(rgba);
        let (data, width, height) =
            self.resize_if_needed(copy, size[0], size[1], settings.max_size);
        let mips = if settings.generate_mipmaps {
            self.generate_mipmaps(&data, width, height)
        } else {
            vec![data]
        };
        self.finish_payload(
            TexturePayload::new(settings.srgb, width, height, mips)?,
            settings,
        )
    }
}
