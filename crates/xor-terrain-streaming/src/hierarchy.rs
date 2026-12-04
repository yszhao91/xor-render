//! 层次瓦片的唯一选择内核。世界长度为米、误差为像素；不拥有 IO、GPU 或作者对象。
//! 内容就绪由资源 Owner 提供，REPLACE 子树必须完整覆盖后才替换父内容。
#[cfg(test)]
mod performance;
mod selection;
#[cfg(test)]
mod tests;
mod types;
mod validation;
pub use types::{
    TileHierarchy, TileNode, TileProjection, TileSelection, TileSelectionBudget, TileView,
};
