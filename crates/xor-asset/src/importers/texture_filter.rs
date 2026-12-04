//! 新显式配方的有界面积过滤；旧 Lanczos 路径不经过此模块。
pub(in crate::importers) mod area;
mod color;
mod coverage;
mod mask_area;
mod normal;
mod plan;
mod tables;
mod working;
pub(in crate::importers) use normal::decode as decode_normal;
pub(super) use plan::FilterPlan;
pub(super) use working::build;
#[cfg(test)]
mod coverage_tests;
#[cfg(test)]
mod tests;
