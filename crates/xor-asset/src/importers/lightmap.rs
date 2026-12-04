//! 外部无方向静态GI载荷；私有像素与同次Cook证明，不提供内置烘焙器。
mod codec;
mod cook_importer;
mod identity;
mod limits;
mod manifest;
mod payload;
#[cfg(test)]
mod tests;

pub use codec::{
    decode_lightmap_payload, encode_lightmap_payload, encoded_lightmap_payload_byte_len,
    encoded_lightmap_payload_decoded_bytes, probe_lightmap_payload, LightmapPayloadReadPlan,
};
pub use cook_importer::LightmapCookImporter;
pub use limits::LightmapPayloadLimits;
pub use manifest::{LightmapBakeSourceProof, LightmapManifest, LightmapReceiver};
pub use payload::LightmapPayload;

pub(super) fn error(message: impl Into<String>) -> xor_base::XorError {
    xor_base::XorError::message(message)
}
