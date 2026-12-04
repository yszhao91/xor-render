//! 资产层的兼容导出与地形资源构建；公共图/类型/IR唯一归xor-xsl。
mod terrain;
pub use terrain::{
    build_terrain_atlas_files, build_terrain_atlas_files_with_heights, build_terrain_atlases,
    terrain_source_digest, terrain_substrate_controlled, terrain_substrate_shader_library,
    TerrainMaterialAtlasFiles, TerrainMaterialAtlases, TerrainMaterialBuildLimits,
    TerrainMaterialLayer, TerrainMaterialMicroHeight, TerrainMaterialRecipe,
    TerrainSubstrateRuleV1, TERRAIN_SUBSTRATE_SEMANTICS_VERSION,
};
pub use xor_xsl::material_graph::*;
// 兼容根路径只导出共用程序合同，不新增资产侧编译器或Native旁路。
pub use xor_xsl::{compile_material_program, CompiledMaterialProgram, MaterialProgramArtifact};
#[cfg(test)]
mod height_blend_tests;
#[cfg(test)]
mod tests;
