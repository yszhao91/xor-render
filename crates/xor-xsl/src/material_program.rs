//! Graph与原生WGSL的唯一程序合同；不拥有文件、资产、GPU或发布事务。
mod source;
mod types;
pub use types::{CompiledMaterialProgram, MaterialProgramArtifact, compile_material_program};
#[cfg(test)]
mod tests;

#[cfg(test)]
mod mask_tests;
