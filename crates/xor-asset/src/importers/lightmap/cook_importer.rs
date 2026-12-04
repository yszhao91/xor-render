//! .lightmap主manifest与实际HDR同次捕获；不复读源作proof、不抢.hdr工厂。
mod capture;
mod options;
use super::{error, probe_lightmap_payload, LightmapPayloadLimits};
use crate::{AssetId, AssetImporter, CookArtifactReadLimits, ImportOptions, ImportedSourceOutput};
use std::{borrow::Cow, path::Path};
use xor_base::XorResult;

/// 外部无方向间接GI专用Cook；原Data/Pipeline/cache/发布尾仍是唯一权威。
#[derive(Debug, Clone, Default)]
pub struct LightmapCookImporter {
    limits: LightmapPayloadLimits,
}
impl LightmapCookImporter {
    pub fn new() -> Self {
        Self::default()
    }
    /// 调用者负责填真实旧source/目录owner容量，不能把Arc浅克隆算免费。
    pub fn with_limits(mut self, limits: LightmapPayloadLimits) -> Self {
        self.limits = limits;
        self
    }
}
impl AssetImporter for LightmapCookImporter {
    fn extensions(&self) -> &[&str] {
        &["lightmap"]
    }
    fn normalize_options<'a>(&self, value: &'a ImportOptions) -> XorResult<Cow<'a, ImportOptions>> {
        options::normalize(value)
    }
    fn import(&self, path: &Path, value: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let normalized = self.normalize_options(value)?;
        self.import_normalized(path, normalized.as_ref())
    }
    fn import_normalized(
        &self,
        path: &Path,
        value: &ImportOptions,
    ) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let imported = self.import_with_source_proof(path, value, None)?;
        Ok((imported.data, imported.dependencies))
    }
    fn import_with_source_proof(
        &self,
        path: &Path,
        value: &ImportOptions,
        root: Option<&Path>,
    ) -> XorResult<ImportedSourceOutput> {
        options::validate(value)?;
        capture::cook(path, root, self.limits)
    }
    fn import_with_cook_retained(
        &self,
        path: &Path,
        value: &ImportOptions,
        root: Option<&Path>,
        retained: u64,
    ) -> XorResult<ImportedSourceOutput> {
        let mut bounded = self.clone();
        bounded.limits.retained_source_bytes = bounded
            .limits
            .retained_source_bytes
            .checked_add(retained)
            .ok_or_else(|| error("lightmap cache retained容量溢出"))?;
        bounded.import_with_source_proof(path, value, root)
    }
    fn requires_source_proof(&self) -> bool {
        true
    }
    fn cook_artifact_fingerprint(&self, value: &ImportOptions) -> XorResult<Option<[u8; 32]>> {
        options::validate(value)?;
        Ok(super::identity::fingerprint())
    }
    fn cook_artifact_read_limits(&self) -> CookArtifactReadLimits {
        CookArtifactReadLimits {
            max_wire_bytes: 320 << 20,
            max_joint_bytes: self.limits.max_cpu_peak_bytes.min(1 << 30),
            retained_source_bytes: self.limits.retained_source_bytes,
            decode_multiplier: 3,
            fixed_working_bytes: 4 << 20,
        }
    }
    fn validate_cook_artifact(&self, bytes: &[u8], dependencies: &[AssetId]) -> XorResult<()> {
        crate::importers::cook_artifact_identity::no_dependencies(dependencies)?;
        probe_lightmap_payload(bytes, self.limits).map(|_| ())
    }
}
