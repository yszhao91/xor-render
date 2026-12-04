//! 显式作者提供的网格 LOD 链；不生成简化几何，不改变对象身份。
mod bounds;
mod catalog;
mod identity;
mod types;
mod validation;

pub use catalog::{MeshLodAssetCatalog, ResolvedMeshLodChain};
pub use identity::validate_lod_chain_identities;
pub use types::{
    MeshLodFallback, RenderMeshLodChain, RenderMeshLodLevel, RenderMeshLodValidationError,
};
#[cfg(test)]
mod tests;
