//! 模型图片复用已解码RGBA；不二次读取/解码，不另造过滤核。
use super::super::texture_filter::{build, FilterPlan};
use super::*;
use xor_base::XorError;
impl TextureImporter {
    pub(in crate::importers) fn payload_from_rgba(
        &self,
        bytes: &[u8],
        width: u32,
        height: u32,
        settings: &TextureImportSettings,
        limits: TextureMipBuildLimits,
    ) -> XorResult<TexturePayload> {
        if settings.mip_recipe == TextureMipRecipe::LegacyBytes
            || !matches!(settings.format, TextureFormat::Rgba8 | TextureFormat::Bc7)
        {
            return Err(XorError::message("模型borrowed过滤要求显式用途和RGBA8/BC7"));
        }
        let plan = FilterPlan::new([width, height], bytes.len() as u64, settings, limits)?;
        let mut copy = Vec::new();
        copy.try_reserve_exact(bytes.len())
            .map_err(|e| XorError::message(format!("模型RGBA copy分配失败:{e}")))?;
        copy.extend_from_slice(bytes);
        self.finish_payload(build(copy, plan, settings)?, settings)
    }
}
