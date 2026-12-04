//! 包39材质用途的一项记录；不修改独立Module packet3的来源合同。
use super::{PostProcessMaterialArtifact, PostProcessMaterialProgram};
use crate::{shader_module_asset::wire, AssetId, AssetVersion, ImportedSourceProof};
use serde::{Deserialize, Serialize};
use xor_base::XorResult;

/// 原Module wire的JSON字节数组最坏展开及有界XMT来源目录余量；非GPU/IR容量。
pub const MAX_POST_PROCESS_PROGRAM_BYTES: usize = 512 << 10;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Published {
    asset_id: AssetId,
    version: u64,
    source_proof: ImportedSourceProof,
    artifact: PostProcessMaterialArtifact,
}
impl PostProcessMaterialProgram {
    /// 原RenderAssetPackage外清单/版本统一持有本记录，不另建发布目录。
    pub fn to_package_bytes(&self) -> XorResult<Vec<u8>> {
        let report = self.module().report();
        let bytes = serde_json::to_vec(&Published {
            asset_id: report.asset_id(),
            version: report.version().get(),
            source_proof: report.source_proof().clone(),
            artifact: self.artifact().clone(),
        })
        .map_err(wire::fail)?;
        if bytes.len() > MAX_POST_PROCESS_PROGRAM_BYTES {
            return Err(wire::fail("ScenePost发布记录超过512KiB"));
        }
        Ok(bytes)
    }
    /// 离源Reader只复验记录和共同Module，不访问源文件/旁路Cook或伪造当前proof。
    pub fn from_package_bytes(bytes: &[u8]) -> XorResult<Self> {
        if bytes.len() > MAX_POST_PROCESS_PROGRAM_BYTES {
            return Err(wire::fail("ScenePost发布记录超过512KiB"));
        }
        let p: Published = serde_json::from_slice(bytes).map_err(wire::fail)?;
        Self::from_cook(
            p.asset_id,
            AssetVersion::new(p.version),
            p.source_proof,
            p.artifact,
        )
    }
}
