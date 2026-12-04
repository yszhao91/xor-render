//! 不可变环境源的验证构造、规范浮点内容身份与一次性half量化。
mod error;
mod identity;
mod preparation;
mod quantization;
mod source;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
pub use error::EnvironmentAssetError;
pub use identity::{validate_environment_identities, EnvironmentAssetKey};
pub use quantization::EnvironmentQuantization;
pub use source::RenderEnvironmentAsset;
pub use xor_asset::{EnvironmentColorimetry, EnvironmentMetadata, EnvironmentRadianceUnit};
