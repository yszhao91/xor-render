//! 资产导入管线的注册、缓存与严格冷导入装配。

use crate::asset_id::AssetId;
use crate::dependency_graph::{AssetDependencyEdge, DependencyGraph};
use crate::version_manager::{AssetVersion, AssetVersionManager};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use xor_base::XorResult;

mod metadata;
use metadata::ImportMetadataStore;

mod artifact_cache;
pub use artifact_cache::{CookArtifactCacheLimits, CookArtifactCacheStats, CookArtifactReadLimits};
mod cache;
mod cook;
mod cook_execute;
mod cook_produce;
mod cook_publish;
mod fingerprint;
mod operation;
mod registry;
mod role_cook;
mod shader_module;
mod source_proof;
mod texture_roles;
mod types;
pub(crate) use source_proof::validate_shape as validate_imported_source_shape;
pub use source_proof::verify_imported_source_proof;
pub use texture_roles::{
    resolved_texture_role_recipe, texture_role_asset_key, texture_role_recipe_from_suffix,
    ImportedTextureRole, ImportedTextureRoleOutput, TextureRoleCookResult,
    TextureRoleImportRequest, MAX_TEXTURE_ROLES_PER_SOURCE,
};
pub use types::{
    AssetImporter, ImportOptions, ImportResult, ImportedSourceDependency, ImportedSourceOutput,
    ImportedSourceProof,
};

/// 资源导入管线
///
/// 管理资源的导入流程，支持：
/// - 注册导入器
/// - 自动选择合适的导入器
/// - 版本管理和增量导入
/// - 依赖关系追踪
/// - 导入缓存
pub struct ImportPipeline {
    /// 导入器映射：扩展名 -> 导入器
    importers: HashMap<String, Arc<dyn AssetImporter>>,
    /// 版本管理器
    version_manager: Arc<Mutex<AssetVersionManager>>,
    /// 依赖图
    dependency_graph: Arc<Mutex<DependencyGraph>>,
    /// 路径到资源ID的映射
    path_to_asset: Arc<Mutex<HashMap<PathBuf, AssetId>>>,
    /// 项目拥有的持久导入元数据；未配置项目根时保持纯内存模式。
    metadata_store: Option<Arc<Mutex<ImportMetadataStore>>>,
    // 整个冷执行窗口共用锁；活动reader持锁即pin，GC不会删读取中的blob。
    artifact_cache: Option<Arc<Mutex<artifact_cache::CookArtifactCache>>>,
}

impl Default for ImportPipeline {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod cook_tests;
#[cfg(test)]
mod mip_recipe_tests;
#[cfg(test)]
mod multi_recipe_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod texture_role_tests;
