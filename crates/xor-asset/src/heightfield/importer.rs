//! 原Importer/Pipeline同次有界捕获；源文件即唯一规范高度codec。
use super::{payload::invalid, probe_heightfield_payload, HeightfieldLimits};
use crate::{
    AssetId, AssetImporter, CookArtifactReadLimits, ImportOptions, ImportedSourceDependency,
    ImportedSourceOutput, ImportedSourceProof,
};
use std::{borrow::Cow, fs::File, io::Read, path::Path};
use xor_base::XorResult;

/// `.heightfield`沿原Data来源、Cook身份和缓存，不注册另一资源服务。
#[derive(Default, Clone)]
pub struct HeightfieldCookImporter {
    limits: HeightfieldLimits,
}
impl HeightfieldCookImporter {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_limits(mut self, limits: HeightfieldLimits) -> Self {
        self.limits = limits;
        self
    }
}
impl AssetImporter for HeightfieldCookImporter {
    fn extensions(&self) -> &[&str] {
        &["heightfield"]
    }
    fn normalize_options<'a>(&self, value: &'a ImportOptions) -> XorResult<Cow<'a, ImportOptions>> {
        if !value.metadata.is_empty() || value.compression_quality.is_some() {
            return Err(invalid("高度源不支持像素压缩或隐含重采样配方"));
        }
        if !value.generate_thumbnail {
            return Ok(Cow::Borrowed(value));
        }
        let mut next = value.clone();
        next.generate_thumbnail = false;
        Ok(Cow::Owned(next))
    }
    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let normalized = self.normalize_options(options)?;
        let result = self.import_with_source_proof(path, normalized.as_ref(), None)?;
        Ok((result.data, result.dependencies))
    }
    fn import_with_source_proof(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: Option<&Path>,
    ) -> XorResult<ImportedSourceOutput> {
        self.normalize_options(options)?;
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("heightfield"))
        {
            return Err(invalid("高度Cook必须来自.heightfield"));
        }
        let mut file = File::open(path).map_err(|e| invalid(&e.to_string()))?;
        let length = file.metadata().map_err(|e| invalid(&e.to_string()))?.len();
        if length
            > self
                .limits
                .max_source_bytes
                .checked_add(48)
                .ok_or_else(|| invalid("高度长度溢出"))?
            || length
                .checked_add(self.limits.retained_source_bytes)
                .is_none_or(|n| n > self.limits.max_cpu_peak_bytes)
        {
            return Err(invalid("高度实际源超过联合容量"));
        }
        let length = usize::try_from(length).map_err(|_| invalid("高度源超过主机地址"))?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(length)
            .map_err(|_| invalid("高度源捕获分配失败"))?;
        bytes.resize(length, 0);
        file.read_exact(&mut bytes)
            .map_err(|e| invalid(&e.to_string()))?;
        if file.read(&mut [0]).map_err(|e| invalid(&e.to_string()))? != 0 {
            return Err(invalid("高度源捕获期间增长"));
        }
        probe_heightfield_payload(&bytes, self.limits)?;
        let directory = path.parent().unwrap_or(Path::new("."));
        let source_proof = ImportedSourceProof {
            main: ImportedSourceDependency::from_bytes(root.unwrap_or(directory), path, &bytes)?,
            external: Vec::new(),
        };
        Ok(ImportedSourceOutput {
            data: bytes,
            dependencies: Vec::new(),
            source_proof: Some(source_proof),
        })
    }
    fn requires_source_proof(&self) -> bool {
        true
    }
    fn cook_artifact_fingerprint(&self, options: &ImportOptions) -> XorResult<Option<[u8; 32]>> {
        use sha2::{Digest, Sha256};
        self.normalize_options(options)?;
        Ok(Some(Sha256::digest(b"xor-heightfield-float32-v1").into()))
    }
    fn cook_artifact_read_limits(&self) -> CookArtifactReadLimits {
        CookArtifactReadLimits {
            max_wire_bytes: self.limits.max_source_bytes.saturating_add(48),
            max_joint_bytes: self.limits.max_cpu_peak_bytes,
            retained_source_bytes: self.limits.retained_source_bytes,
            decode_multiplier: 3,
            fixed_working_bytes: 48,
        }
    }
    fn validate_cook_artifact(&self, bytes: &[u8], dependencies: &[AssetId]) -> XorResult<()> {
        if !dependencies.is_empty() {
            return Err(invalid("高度源不能隐含外部依赖"));
        }
        probe_heightfield_payload(bytes, self.limits).map(|_| ())
    }
    fn import_with_cook_retained(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: Option<&Path>,
        retained: u64,
    ) -> XorResult<ImportedSourceOutput> {
        let mut next = self.clone();
        next.limits.retained_source_bytes = next
            .limits
            .retained_source_bytes
            .checked_add(retained)
            .ok_or_else(|| invalid("高度缓存retained溢出"))?;
        next.import_with_source_proof(path, options, root)
    }
}
