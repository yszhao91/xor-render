//! 独立 f64 面积与方向定义；不用生产 WGSL 或其 Hammersley 序列。
mod brdf;
mod convergence;
mod geometry;
mod integration;
mod panorama;
mod tests;

pub(super) use brdf::{dfg_at, dfg_row, full_specular, prefilter};
pub(super) use convergence::dfg_table;
pub(super) use geometry::{cube_direction, cube_omega, dot, panorama_direction, unit};
pub(super) use integration::{diffuse, sphere, Grid};
pub(super) use panorama::Panorama;
