//! HDR照明环境的独立导入合同；不走普通RGBA8纹理与渲染后端。
mod codec;
mod context;
mod cook_importer;
mod decode;
mod error;
mod header;
mod metadata;
mod payload;
mod probe;
mod probed_decode;
pub(in crate::importers) mod radiance_image;
#[cfg(test)]
mod tests;
mod validation;
pub use codec::{
    decode_environment_payload, encode_environment_payload, encoded_environment_payload_byte_len,
    encoded_environment_payload_decoded_bytes, probe_environment_payload, EnvironmentPayloadLimits,
    EnvironmentPayloadProbe,
};
pub use context::{EnvironmentImportContext, EnvironmentImportSettings, EnvironmentRadiancePolicy};
pub use cook_importer::EnvironmentCookImporter;
pub use decode::EnvironmentImporter;
pub use error::EnvironmentImportError;
pub use metadata::{EnvironmentColorimetry, EnvironmentMetadata, EnvironmentRadianceUnit};
pub use payload::EnvironmentPayload;
pub use probe::EnvironmentImportProbe;
