use super::super::{RenderMeshAsset, RenderMeshLodChain, RenderMeshLodValidationError};
use xor_asset::{model_lod_directory::ModelLodDirectory, AssetId};

/// 应用桥传入中立资产 ID、实际已映射载荷和就绪事实；L1 不依赖编辑器服务。
pub struct ImportedModelLodSource<'a> {
    pub asset_id: AssetId,
    pub mesh: &'a RenderMeshAsset,
    pub ready: bool,
}
/// 独立作者目录及其稳定资产身份，不依赖编辑器服务的具体实现。
pub struct ImportedModelLodDirectory<'a> {
    pub asset_id: AssetId,
    pub directory: &'a ModelLodDirectory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// 目录绑定结果；没有完整就绪来源时只保留基础模型。
pub enum ModelLodBindingState {
    Bound,
    MissingModel,
    ModelNotReady,
    StaleRevision,
}
#[derive(Debug, Clone, PartialEq, Eq)]
/// 供现有资产诊断查询展示的逐目录结果。
pub struct ModelLodBindingStatus {
    pub directory_id: AssetId,
    pub state: ModelLodBindingState,
}

/// meshes只含粗层别名；普通模型资产和对象身份由原快照保留。
pub struct ImportedModelLodBundle {
    pub meshes: Vec<RenderMeshAsset>,
    pub chains: Vec<RenderMeshLodChain>,
    pub statuses: Vec<ModelLodBindingStatus>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
/// 冷快照构造失败原因；错误不得发布部分 GPU 资产目录。
pub enum ImportedModelLodError {
    Directory(String),
    AmbiguousSource,
    InvalidSourceKey,
    InvalidDirectoryShape,
    Render(RenderMeshLodValidationError),
}
impl std::fmt::Display for ImportedModelLodError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Directory(message) => output.write_str(message),
            Self::AmbiguousSource => output.write_str("模型细节来源目录有重复身份"),
            Self::InvalidSourceKey => output.write_str("模型细节来源键与真实资产身份不符"),
            Self::InvalidDirectoryShape => output.write_str("模型细节引用目录形状无效"),
            Self::Render(error) => std::fmt::Display::fmt(error, output),
        }
    }
}
impl std::error::Error for ImportedModelLodError {}
