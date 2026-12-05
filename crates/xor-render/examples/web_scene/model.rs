//! 只接原Owner静态模型payload；校验后冷映射一次，不在重绘时重新解码。
use super::super::model_payload::limits;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use xor_asset::importers::model_importer::decode_model_payload;
use xor_render::production::model_bundle::static_payload_bytes;
#[path = "../shared/model_preview.rs"]
pub(super) mod preview;

pub(super) struct ImportedModel {
    pub prepared: preview::PreparedModel,
    pub digest: String,
    pub payload_bytes: usize,
    pub logical_asset_bytes: u64,
}

pub(super) fn digest(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() as u64 > limits().max_output_bytes {
        return Err("演示模型payload超出原有界输入合同".into());
    }
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

impl ImportedModel {
    pub fn load(bytes: &[u8], revision: u64, digest: String) -> Result<Self, String> {
        let model = decode_model_payload(bytes, limits()).map_err(|e| e.to_string())?;
        let prepared = preview::prepare("studio-model", revision, &model)?;
        let logical_asset_bytes = static_payload_bytes(&prepared.assets)?;
        Ok(Self {
            prepared,
            digest,
            payload_bytes: bytes.len(),
            logical_asset_bytes,
        })
    }
    pub fn receipt(&self, reused: bool) -> Value {
        json!({"stage":"validated_static_model_payload","reused_payload":reused,
            "digest":self.digest,"payload_bytes":self.payload_bytes,
            "logical_asset_bytes":self.logical_asset_bytes,"logical_bytes_are_vram":false,
            "model":self.prepared.report})
    }
}
