//! 作者旁车到已有 GPU LOD 资产目录的纯冷映射。
mod mapping;
mod types;
pub use mapping::prepare_model_lods;
pub use types::{
    ImportedModelLodBundle, ImportedModelLodDirectory, ImportedModelLodError,
    ImportedModelLodSource, ModelLodBindingState, ModelLodBindingStatus,
};
#[cfg(test)]
mod tests;
