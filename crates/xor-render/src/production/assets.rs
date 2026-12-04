//! 资产合同按网格、材质纹理与快照职责装配。
mod animation;
mod mesh;
mod primitive;
pub use primitive::RenderPrimitiveBinding;
mod normal_moments;
mod snapshot;
mod terrain_control;
mod texture;
pub use animation::{RenderMeshAnimation, RenderPrimitiveAnimation};
pub use mesh::{RenderMeshAsset, RenderMeshValidationError, RenderMeshVertex, RenderSubmesh};
pub use normal_moments::RenderNormalMomentAsset;
pub use snapshot::RenderAssetSnapshot;
pub use terrain_control::RenderTerrainControlAsset;
pub use texture::{RenderTextureAsset, RenderTextureMip, RenderTextureValidationError};
#[cfg(test)]
#[path = "assets/tests.rs"]
mod tests;
