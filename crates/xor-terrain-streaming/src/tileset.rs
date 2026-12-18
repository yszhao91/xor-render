//! 3D Tiles 1.1 显式树的 REPLACE/box/sphere/glTF 子集。
//! 未支持的语义明确拒绝，不能当作普通静态网格静默丢弃。
mod bounds;
mod decode;
mod pages;
mod reference;
pub use pages::PageDescriptor;
pub use reference::{ClosedSurface, TilesetReference};
#[cfg(test)]
mod tests;
use rcmg_core::Mat4;
use rcmg_spatial::tile_hierarchy::TileHierarchy;

/// 元数据与相同索引的内容世界变换；没有网络、文件或 GPU 副作用。
pub struct ImportedTileset {
    pub hierarchy: TileHierarchy,
    directory: pages::Directory,
    /// 来源显式声明的参考系与单位；None只供未声明来源合同的旧入口。
    pub reference: Option<TilesetReference>,
    /// 可选离线证明。仅用于相机流送，通用来源不推断遮挡体。
    pub closed_surface: Option<ClosedSurface>,
    /// 3D Tiles Z-up 世界变换（米）。glTF Y-up 内容须先绕 X 正转 90 度。
    pub transforms: Vec<Mat4<f64>>,
}
