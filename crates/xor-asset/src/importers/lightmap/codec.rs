//! XORLMP01唯一冷银行；借用预检先验证全段/样本/摘要，再建立像素owner。
mod encoding;
mod probe;
pub use encoding::{
    decode_lightmap_payload, encode_lightmap_payload, encoded_lightmap_payload_byte_len,
    encoded_lightmap_payload_decoded_bytes,
};
pub use probe::{probe_lightmap_payload, LightmapPayloadReadPlan};
const MAGIC: &[u8; 8] = b"XORLMP01";
const HEADER: usize = 68;
const DOMAIN: &[u8] = b"XOR-LIGHTMAP-E-OVER-PI/1\0";

fn metadata_bytes(metadata: &crate::EnvironmentMetadata) -> xor_base::XorResult<Vec<u8>> {
    crate::importers::environment::radiance_image::encode_metadata(metadata)
        .map_err(|e| super::error(e.to_string()))
}
