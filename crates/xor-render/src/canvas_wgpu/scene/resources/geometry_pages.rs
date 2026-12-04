//! 同一几何账本内的实际分页VB/IB；页序号只在当前不可变目录内解释。
mod bind;
mod commit;
mod create;
mod memory;
mod plan;
mod skinning;
#[cfg(test)]
mod tests;
mod types;
mod validation;

pub(in crate::canvas_wgpu::scene) use types::{
    AdmittedGeometryPagesPlan, GeometryPageCapacity, GeometryPages,
};
