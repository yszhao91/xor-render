pub mod anisotropy;
pub mod asset_cache;
pub mod asset_catalog;
pub mod asset_handle;
pub mod asset_id;
pub mod asset_identity;
pub mod asset_packer;
pub mod asset_ref;
pub mod asset_registry;
mod bounded_output;
pub mod cascade_loader;
pub mod clearcoat;
pub mod cook_pipeline;
pub mod dependency_graph;
pub mod events;
mod heightfield;
pub mod import_pipeline;
mod terrain_control;
pub use heightfield::*;
pub use terrain_control::*;
pub mod importers;
pub use importers::MaterialMaskCoverage;
pub mod loader;
pub mod loaders;
pub mod loading;
pub mod lru_cache;
mod material_post_process;
pub use material_post_process::{
    PostProcessMaterialArtifact, PostProcessMaterialProgram, ScenePostViewUniform,
    MAX_POST_PROCESS_PROGRAM_BYTES, SCENE_POST_VIEW_BYTES, SCENE_POST_VIEW_WGSL,
};
pub mod material_graph;
pub mod migration;
pub use material_graph::*;
pub mod model_lod_directory;
pub mod resource_manager;
pub mod scene_asset;
pub mod scene_exporter;
pub mod scene_importer;
pub mod shader_module_asset;
pub mod sheen;
pub mod specular;
pub mod streaming_loader;
pub mod texture_coordinates;
pub mod texture_sampler;
pub mod transmission;
pub mod version_manager;
pub mod volume;
pub mod workflow;

#[cfg(feature = "hot-reload")]
pub mod hot_reload;
#[cfg(all(feature = "hot-reload", not(target_arch = "wasm32")))]
pub mod watcher;
#[cfg(all(feature = "hot-reload", target_arch = "wasm32"))]
#[path = "watcher_web.rs"]
pub mod watcher;

pub use asset_cache::{AssetCache, CachePolicy, CacheStats};
pub use asset_catalog::{
    AssetCatalogDelta, AssetCatalogEntry, AssetCatalogIssue, AssetCatalogScanner,
    AssetCatalogSnapshot, AssetKind,
};
pub use asset_handle::AssetHandle;
pub use asset_id::AssetId;
pub use asset_identity::AssetIdentityStore;
pub use asset_ref::AssetRef;
pub use asset_registry::AssetRegistry;
pub use clearcoat::{
    ClearcoatParameterOverrides, ClearcoatParameters, ClearcoatTextureCoordinates,
    ClearcoatTextureSamplers, MaterialClearcoatTextures,
};
pub use cook_pipeline::{
    CompressionLevel, CookConfig, CookPipeline, CookResult, CookStatistics, CookTask,
    TargetPlatform,
};
pub use dependency_graph::{AssetDependencyEdge, DependencyGraph};
pub use events::ResourceEvent;
pub use import_pipeline::{
    resolved_texture_role_recipe, texture_role_asset_key, texture_role_recipe_from_suffix,
    verify_imported_source_proof, AssetImporter, CookArtifactCacheLimits, CookArtifactCacheStats,
    CookArtifactReadLimits, ImportOptions, ImportPipeline, ImportResult, ImportedSourceDependency,
    ImportedSourceOutput, ImportedSourceProof, ImportedTextureRole, ImportedTextureRoleOutput,
    TextureRoleCookResult, TextureRoleImportRequest,
};
mod imported_asset_exports;
pub use imported_asset_exports::*;
pub use loader::ResourceLoader;
pub use loaders::{
    ImageLoader, JsonLoader, ObjLoader, OggLoader, TextLoader, TomlLoader, WavLoader,
};
pub use loading::{AsyncLoader, LoadingHandle, LoadingState};
pub use lru_cache::LruCache;
pub use scene_asset::{SceneAsset, SceneEntity, SceneMetadata};
pub use scene_exporter::SceneExporter;
pub use scene_importer::SceneImporter;
pub use specular::{
    validate_material_ior, MaterialSpecularTextures, SpecularParameterOverrides,
    SpecularParameters, SpecularTextureCoordinates, SpecularTextureSamplers,
};
pub use streaming_loader::{
    AssetState, LRUCache, LoadPriority, LoadRequest, StreamingLoader, StreamingStats,
};
pub use texture_coordinates::{MaterialTextureCoordinates, TextureUvTransform};
pub use texture_sampler::{
    MaterialTextureSamplers, TextureAddressMode, TextureMagFilter, TextureMinFilter,
    TextureSamplerDescriptor,
};
pub use transmission::{
    MaterialTransmissionTextures, TransmissionParameterOverrides, TransmissionParameters,
    TransmissionTextureCoordinates, TransmissionTextureSamplers,
};
pub use version_manager::{AssetVersion, AssetVersionInfo, AssetVersionManager};
pub use volume::{
    MaterialVolumeTextures, ModelVolumeTransform, VolumeAttenuationDistance,
    VolumeParameterOverrides, VolumeParameters, VolumeTextureCoordinates, VolumeTextureSamplers,
};
pub use workflow::{generate_texture_thumbnail, AssetImportState, AssetThumbnail};

#[cfg(feature = "hot-reload")]
pub use hot_reload::HotReloadManager;
#[cfg(feature = "hot-reload")]
pub use watcher::FileWatcher;

// 动态模型唯一typed源；无第二动画schema。
mod surface_material;
pub use surface_material::*;
mod model_dynamic;
pub use model_dynamic::*;
