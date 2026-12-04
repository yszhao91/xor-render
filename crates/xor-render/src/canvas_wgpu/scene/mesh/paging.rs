//! 冷几何分页保持原CPU拓扑；实际GPU消费只使用同版页内地址。
mod layout;
mod packing;
mod plan;
mod remap;
mod routes;
mod terrain_pages;
mod terrain_bins;
mod types;
mod validation;

pub(in crate::canvas_wgpu::scene) use layout::GeometryPageLayout;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use routes::pack;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use routes::pack_with_limit;
pub(in crate::canvas_wgpu::scene) use routes::pack_with_limit_cancellable;
pub(in crate::canvas_wgpu::scene) use types::{
    GeometryCpuPage, GeometryDrawAddress, GeometryPageExtent, GeometryPageSlot, LogicalLodGeometry,
    ScenePhysicalBin,
};
pub(in crate::canvas_wgpu::scene) use validation::address as validate_address;

#[cfg(test)]
mod tests;
