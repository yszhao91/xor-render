//! 显式灰度微高度的冷构建，仍通过普通ARM作者源与原Cook链发布。
mod budget;
mod decode;
mod files;
mod graph;
mod packing;
mod png_output;
#[cfg(test)]
mod tests;

pub use budget::TerrainMaterialBuildLimits;
pub use files::build_terrain_atlas_files_with_heights;
