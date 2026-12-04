//! 驻留heightfield的冷Mesh/拓扑配对；同Actor、原几何与预算继续唯一权威。
pub(in crate::production) mod borrowed;
mod cold_budget;
mod compile;
mod errors;
mod mesh;
pub(in crate::production) mod scene;
mod settings;
mod source;
mod templates;
mod topology;
mod validation;
pub use settings::{TerrainGridSettings, TerrainGridSettingsError};
pub use source::{RenderTerrainGridAsset, TerrainGeometryChoice, TerrainPatch};
#[cfg(test)]
mod scale_tests;
#[cfg(test)]
mod templates_tests;
#[cfg(test)]
mod tests;
