//! Python内存语义只投影真实WGSL地址/权限/原子，不执行宿主、不另建IR。
mod annotation;
mod calls;
mod globals;
mod place;
mod private;
mod types;
pub(super) use types::{Access, Place, PointerType, Reference, Space};
