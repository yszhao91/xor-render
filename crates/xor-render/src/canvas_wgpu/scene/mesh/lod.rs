//! 已解析显式 LOD 的共享几何计划；GPU 选层不复制对象或来源身份。
mod geometry;
#[cfg(test)]
mod routes;

pub(in crate::canvas_wgpu::scene) use geometry::LodGeometryPlan;
#[cfg(test)]
use geometry::LodSubmeshGeometry;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use routes::{LodRouteCatalogPlan, LodSourceBatch};
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod tests;
