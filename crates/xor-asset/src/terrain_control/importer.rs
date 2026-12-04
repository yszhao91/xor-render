//! 规范控制文件沿原Cook及源证明；局部控制峰值与全Worker联合峰值分别准入。
use super::{limits::invalid, probe_terrain_control_payload, TerrainControlLimits};
use crate::{
    AssetId, AssetImporter, CookArtifactReadLimits, ImportOptions, ImportedSourceDependency,
    ImportedSourceOutput, ImportedSourceProof,
};
use std::{borrow::Cow, fs::File, io::Read, path::Path};
use xor_base::XorResult;
#[derive(Default, Clone)]
pub struct TerrainControlCookImporter {
    limits: TerrainControlLimits,
    joint_retained: u64,
}
impl TerrainControlCookImporter {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_limits(mut self, limits: TerrainControlLimits) -> Self {
        self.limits = limits;
        self
    }
    /// 已持有的其他域载荷由Worker同一账本提供，不挤占控制局部256MiB限额。
    pub fn with_joint_retained(mut self, bytes: u64) -> Self {
        self.joint_retained = bytes;
        self
    }
}
impl AssetImporter for TerrainControlCookImporter {
    fn extensions(&self) -> &[&str] {
        &["terraincontrol"]
    }
    fn normalize_options<'a>(
        &self,
        options: &'a ImportOptions,
    ) -> XorResult<Cow<'a, ImportOptions>> {
        if !options.metadata.is_empty() || options.compression_quality.is_some() {
            return Err(invalid("控制源不支持图片用途、压缩或隐含重采样设置"));
        }
        if !options.generate_thumbnail {
            return Ok(Cow::Borrowed(options));
        }
        let mut next = options.clone();
        next.generate_thumbnail = false;
        Ok(Cow::Owned(next))
    }
    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let options = self.normalize_options(options)?;
        let result = self.import_with_source_proof(path, options.as_ref(), None)?;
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
            .is_some_and(|e| e.eq_ignore_ascii_case("terraincontrol"))
        {
            return Err(invalid(
                "控制Cook必须来自.terraincontrol，不捕获任意PNG/Data",
            ));
        }
        let mut file = File::open(path).map_err(|e| invalid(&e.to_string()))?;
        let length = file.metadata().map_err(|e| invalid(&e.to_string()))?.len();
        if length > self.limits.max_payload_bytes.saturating_add(48)
            || length
                .checked_mul(3)
                .and_then(|n| n.checked_add(self.joint_retained))
                .is_none_or(|n| n > 1 << 30)
            || length
                .checked_mul(3)
                .and_then(|n| n.checked_add(self.limits.retained_source_bytes))
                .is_none_or(|n| n > self.limits.max_cpu_peak_bytes)
        {
            return Err(invalid("控制实际源超过局部或Worker联合容量"));
        }
        let length = usize::try_from(length).map_err(|_| invalid("控制源超过主机地址"))?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(length)
            .map_err(|_| invalid("控制捕获分配失败"))?;
        bytes.resize(length, 0);
        file.read_exact(&mut bytes)
            .map_err(|e| invalid(&e.to_string()))?;
        if file.read(&mut [0]).map_err(|e| invalid(&e.to_string()))? != 0 {
            return Err(invalid("控制源捕获期间增长"));
        }
        probe_terrain_control_payload(&bytes, self.limits)?;
        let source_proof = ImportedSourceProof {
            main: ImportedSourceDependency::from_bytes(
                root.unwrap_or(path.parent().unwrap_or(Path::new("."))),
                path,
                &bytes,
            )?,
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
        Ok(Some(
            Sha256::digest(b"xor-terrain-control-premult-rgba8-v1").into(),
        ))
    }
    fn cook_artifact_read_limits(&self) -> CookArtifactReadLimits {
        CookArtifactReadLimits {
            max_wire_bytes: self.limits.max_payload_bytes.saturating_add(48),
            max_joint_bytes: 1 << 30,
            retained_source_bytes: self.joint_retained,
            decode_multiplier: 3,
            fixed_working_bytes: 48,
        }
    }
    fn validate_cook_artifact(&self, bytes: &[u8], dependencies: &[AssetId]) -> XorResult<()> {
        if !dependencies.is_empty() {
            return Err(invalid("控制源不能隐含外部依赖"));
        }
        let probe = probe_terrain_control_payload(bytes, self.limits)?;
        self.limits.checked(probe.width, probe.height, 3, 48)?;
        Ok(())
    }
    fn import_with_cook_retained(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: Option<&Path>,
        retained: u64,
    ) -> XorResult<ImportedSourceOutput> {
        let mut next = self.clone();
        next.joint_retained = next
            .joint_retained
            .checked_add(retained)
            .ok_or_else(|| invalid("控制缓存联合retained溢出"))?;
        next.import_with_source_proof(path, options, root)
    }
}
#[cfg(test)]
mod tests;
