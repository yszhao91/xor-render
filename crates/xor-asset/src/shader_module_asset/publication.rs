//! 首个Module发布封套；原Cook wire不变，场景材质仍由唯一XMT拥有。
use super::{
    CookedShaderModule, LibraryPublication, ModuleCompileReport, ShaderModuleLanguage,
    ShaderModuleLimits, validation, wire,
};
use crate::{AssetId, AssetVersion, ImportedSourceProof};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use xor_base::XorResult;

const MAGIC: &[u8; 8] = b"XORMODP1";
const HEADER: usize = 16;
const MAX_METADATA_BYTES: usize = 16_384;
/// 单Module发布文件的真实有界读取上限；不包括GPU对象或编译器工作集。
pub const PUBLISHED_SHADER_MODULE_MAX_BYTES: u64 =
    wire::MAX_WIRE_BYTES + MAX_METADATA_BYTES as u64 + HEADER as u64;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    asset_id: AssetId,
    version: u64,
    source_proof: ImportedSourceProof,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    linked_library: Option<LibraryPublication>,
}

impl Identity {
    fn validate(&self, source_limit: u64) -> XorResult<()> {
        if !self.asset_id.is_valid() || self.version == 0 {
            return Err(wire::fail("发布Module身份或成功版本无效"));
        }
        if let Some(library) = &self.linked_library {
            library.validate(self.asset_id, &self.source_proof)?;
        } else if !self.source_proof.external.is_empty() {
            return Err(wire::fail("未声明链接用途的发布Module不能携库源"));
        }
        crate::import_pipeline::validate_imported_source_shape(
            &self.source_proof,
            wire::MAX_SOURCE_BYTES.min(source_limit),
        )
    }
}

impl CookedShaderModule {
    /// 沿原发布事务写入的完整模块文件；不携主机路径、IR或GPU Ready句柄。
    pub fn to_published_bytes(&self) -> XorResult<Vec<u8>> {
        let report = self.report();
        let identity = Identity {
            asset_id: report.asset_id(),
            version: report.version().get(),
            source_proof: report.source_proof().clone(),
            linked_library: report.library_report().cloned(),
        };
        identity.validate(wire::MAX_SOURCE_BYTES)?;
        let metadata = serde_json::to_vec(&identity).map_err(wire::fail)?;
        if metadata.len() > MAX_METADATA_BYTES {
            return Err(wire::fail("发布Module来源目录超过16KiB"));
        }
        let artifact = wire::encode_parts(
            report.language(),
            report.target(),
            self.compiler_fingerprint(),
            report.digest(),
            self.wgsl(),
        )?;
        let mut result = Vec::new();
        result
            .try_reserve_exact(HEADER + metadata.len() + artifact.len())
            .map_err(wire::fail)?;
        result.extend_from_slice(MAGIC);
        result.extend_from_slice(&(metadata.len() as u32).to_le_bytes());
        result.extend_from_slice(&(artifact.len() as u32).to_le_bytes());
        result.extend_from_slice(&metadata);
        result.extend_from_slice(&artifact);
        Ok(result)
    }

    /// 原包文件经过外清单字节数/SHA验证后解码；不读取作者目录或任何Cook缓存。
    /// 仍按当前共同核复验真实生成源，Host另做实际设备/入口/资源预算准入。
    pub fn from_published_bytes(bytes: &[u8], limits: ShaderModuleLimits) -> XorResult<Self> {
        if bytes.len() < HEADER
            || bytes.len() as u64 > PUBLISHED_SHADER_MODULE_MAX_BYTES
            || &bytes[..8] != MAGIC
        {
            return Err(wire::fail("发布Module版本或联合长度无效"));
        }
        let metadata_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let artifact_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if metadata_len > MAX_METADATA_BYTES
            || artifact_len as u64 > wire::MAX_WIRE_BYTES
            || HEADER
                .checked_add(metadata_len)
                .and_then(|n| n.checked_add(artifact_len))
                != Some(bytes.len())
        {
            return Err(wire::fail("发布Module目录/源长度不同或超额"));
        }
        let identity: Identity =
            serde_json::from_slice(&bytes[HEADER..HEADER + metadata_len]).map_err(wire::fail)?;
        identity.validate(limits.max_source_bytes as u64)?;
        let encoded = &bytes[HEADER + metadata_len..];
        let artifact = wire::decode(encoded)?;
        if ShaderModuleLanguage::from_path(std::path::Path::new(
            &identity.source_proof.main.project_path,
        ))? != artifact.language
        {
            return Err(wire::fail("发布来源后缀与实际作者语言不同"));
        }
        let mut checked = validation::validate(
            encoded,
            artifact.language,
            artifact.target,
            limits,
            &identity.source_proof.main.project_path,
        )?;
        if let Some(library) = &identity.linked_library {
            library.verify_entry(artifact.target, &checked.reflection)?;
        }
        checked.library = identity.linked_library;
        let report = ModuleCompileReport::from_parts(
            identity.asset_id,
            AssetVersion::new(identity.version),
            identity.source_proof,
            artifact.target,
            artifact.language,
            checked,
        );
        Ok(Self {
            report,
            wgsl: Arc::from(artifact.source),
            compiler: artifact.compiler,
        })
    }
}
