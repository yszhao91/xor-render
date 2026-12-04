//! 静态渲染资产包的有界纯编解码；不承担文件IO或GPU资源管理。
mod banks;
mod decoding;
mod encoding;
mod error;
mod graph_source;
mod io;
mod material_budget;
mod program_budget;
mod program_source;
mod scene_version;
mod texture_validation;
mod types;
mod validation;
mod version;
mod wire;
mod wire_validation;

pub use decoding::decode_render_asset_package;
pub use encoding::{encode_render_asset_package, encode_render_asset_package_for_scene};
pub use error::RenderAssetPackageError;
pub use program_budget::validate_render_scene_material_graphs;
pub use scene_version::validate_render_scene_package_version;
pub use types::{
    EncodedRenderAssetPackage, LoadedRenderAssets, RenderAssetPackageLimits,
    RenderAssetPackageStats,
};
pub(super) use validation::validate_snapshot_for_scene;
pub use version::RENDER_ASSET_PACKAGE_VERSION;

const MAGIC: &[u8; 8] = b"XORRAPKG";

#[cfg(test)]
mod tests;
