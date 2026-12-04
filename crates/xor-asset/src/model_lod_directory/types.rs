use crate::AssetId;

/// 作者文件只含小描述符；限额不代表 GPU 可支持的几何容量。
#[derive(Debug, Clone, Copy)]
pub struct ModelLodDirectoryLimits {
    pub max_bytes: u64,
    pub max_levels: usize,
    pub max_path_bytes: usize,
}
impl Default for ModelLodDirectoryLimits {
    fn default() -> Self {
        Self {
            max_bytes: 1_048_576,
            max_levels: 64,
            max_path_bytes: 4096,
        }
    }
}

/// 项目根相对路径与真实最后成功模型载荷版本；重导入后须作者重新确认。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelLodReference {
    pub model_path: String,
    pub import_revision: u64,
}

/// 作者须分别保证每个对应子网格相对原层的双向表面距离上界，再取最大值。
/// 不自动证明此值，也不由此保证 UV、法线、切线或材质观感。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelLodLevel {
    pub model_path: String,
    pub import_revision: u64,
    pub geometric_error_local: f32,
}

/// 精确复用原层逐槽材质；不会使用粗模独立材质或放宽渲染器布局校验。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelLodMaterialBinding {
    BaseSlots,
}

/// 独立 `.meshlod` 作者元数据；原 ModelData 的 JSON 格式保持原样。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelLodManifest {
    pub schema_version: u32,
    pub revision: u64,
    pub material_binding: ModelLodMaterialBinding,
    pub base: ModelLodReference,
    pub levels: Vec<ModelLodLevel>,
}

/// 目录解析只冻结来源 ID；缺失引用保留 None，由渲染桥明确回退原层。
#[derive(Debug, Clone, PartialEq)]
pub struct ModelLodDirectory {
    pub manifest: ModelLodManifest,
    pub base_asset: Option<AssetId>,
    pub level_assets: Vec<Option<AssetId>>,
}
impl ModelLodDirectory {
    /// 返回已解析模型身份；缺失引用保留在目录中，由消费者决定保守回退。
    pub fn dependencies(&self) -> Vec<AssetId> {
        self.base_asset
            .into_iter()
            .chain(self.level_assets.iter().copied().flatten())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelLodDirectoryError {
    Io(String),
    Json(String),
    Capacity,
    Schema,
    Revision,
    Path,
    DuplicateReference,
    Metric,
    AmbiguousCatalog,
    UnsupportedModel,
    RevisionCollision,
    RevisionRegression,
}
impl std::fmt::Display for ModelLodDirectoryError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(match self {
            Self::Io(message) | Self::Json(message) => message,
            Self::Capacity => "模型细节目录超过解析限额",
            Self::Schema => "模型细节目录版本不支持",
            Self::Revision => "模型细节目录与模型载荷修订必须非零",
            Self::Path => "模型细节引用必须是项目内规范相对路径",
            Self::DuplicateReference => "模型细节目录重复引用同一模型",
            Self::Metric => "模型细节误差必须有限、非负且非降",
            Self::AmbiguousCatalog => "模型细节目录引用的项目路径有歧义或目录问题",
            Self::UnsupportedModel => "模型细节目录首切片仅支持实际 glTF/GLB 模型",
            Self::RevisionCollision => "同一作者修订不能改变模型细节内容",
            Self::RevisionRegression => "模型细节作者修订不能回退",
        })
    }
}
impl std::error::Error for ModelLodDirectoryError {}
