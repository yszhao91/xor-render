//! 通用Module资源只描述真实WGSL handle及操作，不持GPU对象，不复用15语义槽。
mod annotation;
mod declarations;
pub(super) mod formats;
mod operations;
mod sampling;
mod types;
pub(super) use types::ResourceTy;
