//! 只展开原有冷run，不复制材质键、不筛选对象，也不改变原Args中的实例地址。
mod allocation;
mod builder;
mod routes;
mod shape;
mod types;
mod validation;

pub(in crate::canvas_wgpu::scene) use routes::inspect_actual_routes;
pub(super) use shape::CatalogShape;
pub(in crate::canvas_wgpu::scene) use types::{
    DrawCountCatalog, DrawCountChunk, DrawCountRoute, DrawCountSourceKind,
};
