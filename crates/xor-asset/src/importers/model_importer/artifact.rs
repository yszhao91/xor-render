//! 固定Static producer及原cold limits；payload借用验证与decode同一read-plan。
use super::*;
pub(super) fn identity(
    importer: &ModelImporter,
    options: &ImportOptions,
) -> XorResult<Option<[u8; 32]>> {
    let settings = settings::parse(&importer.default_settings, options)?;
    let encoder = if settings.texture_format == crate::TextureFormat::Bc7 {
        let Some(value) = importer.textures.artifact_encoder_identity() else {
            return Ok(None);
        };
        Some(value)
    } else {
        None
    };
    Ok(super::super::cook_artifact_identity::fingerprint(
        b"model-static-alpha-coverage-v2",
        format!("{settings:?}").as_bytes(),
        encoder,
    ))
}
pub(super) fn limits(importer: &ModelImporter) -> crate::CookArtifactReadLimits {
    crate::CookArtifactReadLimits {
        max_wire_bytes: importer.limits.max_output_bytes,
        max_joint_bytes: importer.limits.max_working_bytes,
        retained_source_bytes: 0,
        decode_multiplier: 4,
        // 有界JSON Value+typed目录/字符串与record检查的保守费用，不先解码大bank。
        fixed_working_bytes: importer.limits.max_json_bytes.saturating_mul(8),
    }
}
