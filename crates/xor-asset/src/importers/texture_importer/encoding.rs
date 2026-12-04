//! 显式 BC7 配方只增加派生链，不替换原作者 RGBA。
use super::*;
use xor_base::XorError;
impl TextureImporter {
    pub fn load_payload(
        &self,
        path: &Path,
        settings: &TextureImportSettings,
    ) -> XorResult<TexturePayload> {
        settings.mip_recipe.validate_srgb(settings.srgb)?;
        settings
            .normal_statistics
            .validate_recipe(settings.mip_recipe, settings.srgb)?;
        if settings.mip_recipe != TextureMipRecipe::LegacyBytes
            && settings.compression_quality > 100
        {
            return Err(XorError::message("显式mip配方质量必须在0..100"));
        }
        match settings.format {
            TextureFormat::Rgba8 => {}
            TextureFormat::Bc7 if settings.compression_quality != 80 => {
                return Err(XorError::message(
                    "BC7 固定配方只接受 compression_quality=80（UASTC level2、单线程、RDO关闭）",
                ));
            }
            TextureFormat::Bc7 if self.bc7_encoder.is_none() => {
                return Err(XorError::message(
                    "BC7 Cook 未配置实际编码器；请启用 texture-cook-bc7 并准备已验证 SDK",
                ));
            }
            TextureFormat::Bc7 => {}
            _ => {
                return Err(XorError::message(
                    "当前生产纹理仅支持 RGBA8 或已配置编码器的 BC7 派生链",
                ));
            }
        }
        let payload = if settings.mip_recipe == TextureMipRecipe::LegacyBytes {
            let (data, width, height) = self.load_image(path, settings)?;
            let (data, width, height) =
                self.resize_if_needed(data, width, height, settings.max_size);
            let mipmaps = if settings.generate_mipmaps {
                self.generate_mipmaps(&data, width, height)
            } else {
                vec![data]
            };
            TexturePayload::new(settings.srgb, width, height, mipmaps)?
        } else {
            self.load_quality_payload(path, settings)?
        };
        self.finish_payload(payload, settings)
    }
    pub(super) fn finish_payload(
        &self,
        mut payload: TexturePayload,
        settings: &TextureImportSettings,
    ) -> XorResult<TexturePayload> {
        if settings.format == TextureFormat::Bc7 {
            if settings.compression_quality != 80 || self.bc7_encoder.is_none() {
                return Err(XorError::message("BC7固定配方或实际编码器未满足"));
            }
            payload.validate_bc7_cook_capacity()?;
            let chain = self
                .bc7_encoder
                .as_ref()
                .expect("上方已预检编码器")
                .encode(&payload, settings.compression_quality)?;
            chain.validate_against_author(
                payload.srgb,
                payload
                    .mips
                    .iter()
                    .map(|m| (m.width, m.height, m.rgba8.as_ref())),
            )?;
            payload.cooked_bc7 = Some(Arc::new(chain));
        }
        payload.validate()?;
        Ok(payload)
    }
}
