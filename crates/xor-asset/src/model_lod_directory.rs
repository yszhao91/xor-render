//! 显式作者 LOD 旁车；不改变模型 Cook 载荷或引入运行时简化。
mod read;
mod resolve;
mod types;
mod validate;

pub use read::load_model_lod_manifest;
pub use resolve::ModelLodPathCatalog;
pub use types::{
    ModelLodDirectory, ModelLodDirectoryError, ModelLodDirectoryLimits, ModelLodLevel,
    ModelLodManifest, ModelLodMaterialBinding, ModelLodReference,
};

#[cfg(test)]
mod tests;
