//! 材质驻留/统计配对、208B采样与实际消费者；图身份不是GPU分配身份。
mod api;
mod coating_validation;
#[cfg(test)]
mod encoding_tests;
mod imports;
mod physical;
#[cfg(test)]
mod physical_tests;
mod source_mips;
mod surface_sampling;
pub use surface_sampling::MaterialGraphSurfaceSampling;
mod specular_validation;
mod statistics;
mod statistics_import;
#[cfg(test)]
mod tests;
mod types;
mod validation;
pub(super) use imports::import;
pub use statistics::MaterialGraphNormalMoment;
pub use types::{MaterialGraphLayout, MaterialGraphTexture, MaterialGraphTextureFormat};
pub(super) use validation::validate;

#[cfg(test)]
mod statistics_tests;
