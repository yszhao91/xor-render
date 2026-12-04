//! 三层地表配方和可重建atlas入口，不拥有GPU或场景状态。
mod atlas;
mod files;
mod graph;
mod micro_height;
mod recipe;
mod substrate;
#[cfg(test)]
mod tests;

pub use atlas::{build_terrain_atlases, TerrainMaterialAtlases};
pub use files::{build_terrain_atlas_files, terrain_source_digest, TerrainMaterialAtlasFiles};
pub use micro_height::{build_terrain_atlas_files_with_heights, TerrainMaterialBuildLimits};
pub use recipe::{TerrainMaterialLayer, TerrainMaterialMicroHeight, TerrainMaterialRecipe};
pub use substrate::{
    terrain_substrate_controlled, terrain_substrate_shader_library, TerrainSubstrateRuleV1,
    TERRAIN_SUBSTRATE_SEMANTICS_VERSION,
};
