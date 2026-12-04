//! 同一原源捕获/decoder生成主载荷与用途目录，不从旧mip反推另一种语义。
use super::*;
use crate::{
    ImportedSourceOutput, ImportedSourceProof, ImportedTextureRole, ImportedTextureRoleOutput,
    TextureRoleImportRequest,
};
use image::ImageDecoder;
use xor_base::XorError;
mod build;
mod capture;
mod legacy_work;
mod payload_plan;
pub(in crate::importers::texture_importer) mod plan;
impl TextureImporter {
    pub(super) fn import_roles(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: &Path,
        request: &TextureRoleImportRequest,
    ) -> XorResult<ImportedTextureRoleOutput> {
        let recipes = request.resolved_recipes(options)?;
        let primary = self.get_settings(options, false)?;
        // 和已验证规范目录等长预付，避免64角色时Vec几何扩容到128项。
        let mut settings = Vec::with_capacity(recipes.len() + 1);
        settings.push(primary.clone());
        for &recipe in &recipes {
            let mut role = primary.clone();
            role.mip_recipe = recipe;
            role.srgb = matches!(recipe, TextureMipRecipe::Color { .. });
            if !matches!(recipe, TextureMipRecipe::TangentNormal { .. }) {
                role.normal_statistics = TextureNormalStatistics::Disabled;
            }
            settings.push(role);
        }
        for settings in &settings {
            plan::validate_settings(self, settings)?;
        }
        let limits = TextureMipBuildLimits {
            max_decoded_bytes: request
                .limits
                .max_decoded_bytes
                .min(self.mip_build_limits.max_decoded_bytes)
                .min(1 << 30),
            max_working_bytes: request
                .limits
                .max_working_bytes
                .min(self.mip_build_limits.max_working_bytes)
                .min(1 << 30),
        };
        let (bytes, dependency) = capture::read(path, root, request, limits)?;
        let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(plan::error)?;
        let mut decoder_limits = image::Limits::no_limits();
        decoder_limits.max_alloc = Some(limits.max_decoded_bytes);
        reader.limits(decoder_limits);
        if matches!(
            reader.format(),
            Some(image::ImageFormat::Hdr | image::ImageFormat::OpenExr)
        ) {
            return Err(XorError::message("纹理用途派生不能截断HDR源"));
        }
        let decoder = reader.into_decoder().map_err(plan::error)?;
        let (width, height) = decoder.dimensions();
        // 用途派生只定义原8bit作者输入；不把16bit/浮点静默当规范色彩。
        if !matches!(
            decoder.color_type(),
            image::ColorType::L8
                | image::ColorType::La8
                | image::ColorType::Rgb8
                | image::ColorType::Rgba8
        ) {
            return Err(XorError::message("纹理同源用途仅支持8bit作者输入"));
        }
        plan::joint(
            [width, height],
            decoder.total_bytes(),
            decoder.color_type() == image::ColorType::Rgba8,
            plan::CompressedSource::DecodeOnly(bytes.len() as u64),
            &settings,
            request.retained_source_bytes,
            limits,
        )?;
        let rgba = image::DynamicImage::from_decoder(decoder)
            .map_err(plan::error)?
            .into_rgba8();
        if rgba.dimensions() != (width, height) {
            return Err(XorError::message("用途实际decoder尺寸与准入不同"));
        }
        let rgba = rgba.into_raw();
        // 捕获摘要已独立持有；decoder完成后不让压缩源Vec与后续过滤工作链同活。
        drop(bytes);
        let primary = self
            .role_payload(&rgba, [width, height], &settings[0], limits)?
            .encode()?;
        let mut roles = Vec::with_capacity(recipes.len());
        for (recipe, settings) in recipes.into_iter().zip(&settings[1..]) {
            // 当前payload在encode后即释放；只保返回wire，避免无用并行作者链。
            let data = self
                .role_payload(&rgba, [width, height], settings, limits)?
                .encode()?;
            roles.push(ImportedTextureRole { recipe, data });
        }
        Ok(ImportedTextureRoleOutput {
            primary: ImportedSourceOutput {
                data: primary,
                dependencies: Vec::new(),
                source_proof: Some(ImportedSourceProof {
                    main: dependency,
                    external: Vec::new(),
                }),
            },
            roles,
        })
    }
}
