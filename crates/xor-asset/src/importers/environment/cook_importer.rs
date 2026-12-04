//! HDR专用Cook入口；复用原Radiance解析，主proof来自本次解码的同一份捕获字节。
mod capture;
mod options;
#[cfg(test)]
mod tests;

use super::{EnvironmentImportContext, EnvironmentImportSettings};
use crate::{AssetId, AssetImporter, ImportOptions, ImportedSourceOutput};
use std::{borrow::Cow, path::Path};
use xor_base::XorResult;

/// 只处理Data中的.hdr；不替代原EnvironmentImporter的同步/探测接口。
#[derive(Debug, Clone, Default)]
pub struct EnvironmentCookImporter {
    context: EnvironmentImportContext,
    settings: EnvironmentImportSettings,
}
impl EnvironmentCookImporter {
    pub fn new() -> Self {
        Self::default()
    }
    /// 额度只限定一次冷操作，不改变radiance语义或其他Importer的修订。
    pub fn with_context(mut self, context: EnvironmentImportContext) -> Self {
        self.context = context;
        self
    }
    pub fn with_settings(mut self, settings: EnvironmentImportSettings) -> Self {
        self.settings = settings;
        self
    }
}
impl AssetImporter for EnvironmentCookImporter {
    fn extensions(&self) -> &[&str] {
        &["hdr"]
    }

    fn cook_artifact_fingerprint(&self, options: &ImportOptions) -> XorResult<Option<[u8; 32]>> {
        options::validate(options, self.settings)?;
        Ok(super::super::cook_artifact_identity::fingerprint(
            b"radiance-rgbe-env01",
            b"preserve",
            None,
        ))
    }
    fn cook_artifact_read_limits(&self) -> crate::CookArtifactReadLimits {
        crate::CookArtifactReadLimits {
            max_wire_bytes: 256 << 20,
            max_joint_bytes: self.context.max_cpu_peak_bytes,
            retained_source_bytes: self.context.retained_source_bytes,
            decode_multiplier: 4,
            fixed_working_bytes: self.context.max_header_bytes.saturating_mul(8),
        }
    }
    fn validate_cook_artifact(&self, bytes: &[u8], dependencies: &[AssetId]) -> XorResult<()> {
        super::super::cook_artifact_identity::no_dependencies(dependencies)?;
        super::probe_environment_payload(
            bytes,
            super::EnvironmentPayloadLimits {
                max_cpu_peak_bytes: self.context.max_cpu_peak_bytes,
                max_dimension: self.context.max_dimension,
                max_metadata_bytes: self.context.max_header_bytes.min(65_536),
                retained_source_bytes: self.context.retained_source_bytes,
                ..Default::default()
            },
        )
        .map(|_| ())
        .map_err(|e| xor_base::XorError::message(e.to_string()))
    }
    fn import_with_cook_retained(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: Option<&Path>,
        retained: u64,
    ) -> XorResult<ImportedSourceOutput> {
        let mut bounded = self.clone();
        bounded.context.retained_source_bytes = bounded
            .context
            .retained_source_bytes
            .checked_add(retained)
            .ok_or_else(|| xor_base::XorError::message("HDR cache retained容量溢出"))?;
        bounded.import_with_source_proof(path, options, root)
    }
    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let normalized = self.normalize_options(options)?;
        self.import_normalized(path, normalized.as_ref())
    }
    fn normalize_options<'a>(
        &self,
        options: &'a ImportOptions,
    ) -> XorResult<Cow<'a, ImportOptions>> {
        options::normalize(options, self.settings)
    }
    fn import_normalized(
        &self,
        path: &Path,
        options: &ImportOptions,
    ) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        options::validate(options, self.settings)?;
        let captured = capture::load(path, self.context, self.settings)?;
        Ok((captured.data, Vec::new()))
    }
    fn import_with_source_proof(
        &self,
        path: &Path,
        options: &ImportOptions,
        project_root: Option<&Path>,
    ) -> XorResult<ImportedSourceOutput> {
        options::validate(options, self.settings)?;
        let captured = capture::load(path, self.context, self.settings)?;
        let root = project_root.unwrap_or_else(|| {
            path.parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
        });
        let main = crate::ImportedSourceDependency::from_bytes(root, path, &captured.source)?;
        Ok(ImportedSourceOutput {
            data: captured.data,
            dependencies: Vec::new(),
            source_proof: Some(crate::ImportedSourceProof {
                main,
                external: Vec::new(),
            }),
        })
    }
    fn requires_source_proof(&self) -> bool {
        true
    }
}
