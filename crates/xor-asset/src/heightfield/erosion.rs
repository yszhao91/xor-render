//! 有界冷作者侵蚀：只派生原FLOAT32高度载荷，不建立另一地形或运行时水体。
mod budget;
mod grid;
mod hydraulic;
mod recipe;
mod run;
mod stats;
#[cfg(test)]
mod tests;
mod thermal;
pub use budget::{HeightfieldErosionLimits, HeightfieldErosionPlan};
pub use recipe::{
    HeightfieldErosionRecipe, HeightfieldHydraulicErosion, HeightfieldThermalErosion,
};
pub use run::erode_heightfield;
pub use stats::{
    HeightfieldErosionProgress, HeightfieldErosionResult, HeightfieldErosionStatistics,
};
