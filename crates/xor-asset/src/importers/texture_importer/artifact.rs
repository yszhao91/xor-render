//! 所有作者载荷都借用验收；依赖身份或实际 BC7 身份未知时保导入、不复用产物。
use super::*;
use crate::CookArtifactReadLimits;
impl TextureImporter {
    pub(in crate::importers) fn artifact_identity(
        &self,
        options: &ImportOptions,
    ) -> XorResult<Option<[u8; 32]>> {
        let settings = self.get_settings(options, false)?;
        let encoder = if settings.format == TextureFormat::Bc7 {
            let Some(value) = self
                .bc7_encoder
                .as_ref()
                .and_then(|v| v.producer_fingerprint())
            else {
                return Ok(None);
            };
            Some(value)
        } else {
            None
        };
        // Debug仅作为此版本内部稳定typed设置序列；源码/依赖改动也同步改变身份。
        Ok(super::super::cook_artifact_identity::fingerprint(
            b"texture",
            format!("{settings:?}").as_bytes(),
            encoder,
        ))
    }
    pub(in crate::importers) fn artifact_encoder_identity(&self) -> Option<[u8; 32]> {
        self.bc7_encoder
            .as_ref()
            .and_then(|v| v.producer_fingerprint())
    }
    pub(super) fn preflight_artifact_primary(
        &self,
        path: &Path,
        options: &ImportOptions,
        retained: u64,
    ) -> XorResult<()> {
        use image::ImageDecoder;
        let settings = self.get_settings(options, false)?;
        let mut reader = image::ImageReader::open(path)
            .map_err(|e| xor_base::XorError::message(e.to_string()))?
            .with_guessed_format()
            .map_err(|e| xor_base::XorError::message(e.to_string()))?;
        let mut gate = image::Limits::no_limits();
        gate.max_alloc = Some(self.mip_build_limits.max_decoded_bytes);
        reader.limits(gate);
        let decoder = reader
            .into_decoder()
            .map_err(|e| xor_base::XorError::message(e.to_string()))?;
        let (w, h) = decoder.dimensions();
        let source = std::fs::metadata(path)
            .map_err(|e| xor_base::XorError::message(e.to_string()))?
            .len();
        // 包含原Legacy Lanczos/native转换、最终wire+typed copy、BC7编码工作和缓存目录。
        // 不把legacy16bit原图强制改成8bit角色入口，原作者字节/Proof flavor保持。
        roles::plan::joint(
            [w, h],
            decoder.total_bytes(),
            // 普通Legacy仍调用to_rgba8复制原图；仅显式quality消费RGBA8原Vec。
            settings.mip_recipe != TextureMipRecipe::LegacyBytes
                && decoder.color_type() == image::ColorType::Rgba8,
            roles::plan::CompressedSource::ThroughBuild(source),
            &[settings],
            retained,
            self.mip_build_limits,
        )
        .map(|_| ())
    }
    pub(super) fn artifact_limits(&self) -> CookArtifactReadLimits {
        CookArtifactReadLimits {
            max_wire_bytes: self.mip_build_limits.max_decoded_bytes.min(1 << 30),
            max_joint_bytes: self.mip_build_limits.max_working_bytes.min(1 << 30),
            retained_source_bytes: 0,
            decode_multiplier: 4,
            fixed_working_bytes: 65_536,
        }
    }
}
