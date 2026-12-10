//! 统一公共合同导出；聚合入口只声明模块和装配。
pub use super::asset_package::{
    decode_render_asset_package, encode_render_asset_package,
    encode_render_asset_package_for_scene, validate_render_scene_material_graphs,
    validate_render_scene_package_version, EncodedRenderAssetPackage, LoadedRenderAssets,
    RenderAssetPackageError, RenderAssetPackageLimits, RenderAssetPackageStats,
    RENDER_ASSET_PACKAGE_VERSION,
};
pub use super::assets::{
    RenderAssetSnapshot, RenderMeshAnimation, RenderMeshAsset, RenderMeshValidationError,
    RenderMeshVertex, RenderNormalMomentAsset, RenderPrimitiveAnimation, RenderPrimitiveBinding,
    RenderSubmesh, RenderTerrainControlAsset, RenderTextureAsset, RenderTextureMip,
    RenderTextureValidationError,
};
pub use super::config::{
    BloomConfig, DebugViewMode, PostProcessSettings, PostProcessSettingsError,
    ProductionRendererConfig, ShadowQuality, TonemapOperator,
};
pub use super::diagnostics::{FrameAttachmentPoolDiagnostics, SharedSurfaceDiagnostics};
pub use super::diagnostics::{
    GpuTimingStatus, ParticleDiagnostics, ProductionFrameDiagnostics, RendererCapabilities,
    SceneProgramDiagnostics,
};
pub use super::draw_count_memory::DrawCountBufferMemory;
pub use super::environment_assets::{
    validate_environment_identities, EnvironmentAssetError, EnvironmentAssetKey,
    EnvironmentColorimetry, EnvironmentMetadata, EnvironmentQuantization, EnvironmentRadianceUnit,
    RenderEnvironmentAsset,
};
pub use super::environment_diagnostics::{
    EnvironmentDiagnostics, EnvironmentMemory, ReflectionProbeDiagnostics,
    ENVIRONMENT_COOK_ALGORITHM_ID, ENVIRONMENT_COOK_ALGORITHM_REVISION,
};
pub use super::environment_parameters::EnvironmentParameters;
pub use super::environment_preparation::{
    EnvironmentPreparationConfig, EnvironmentPreparationDeferReason,
    EnvironmentPreparationDiagnostics, EnvironmentPreparationError, EnvironmentPreparationHandle,
    EnvironmentPreparationPoll, EnvironmentPreparationService, EnvironmentPreparationStage,
    EnvironmentPreparationTimings, EnvironmentPrepareRequest, EnvironmentPreparedResult,
    ENVIRONMENT_PREPARATION_CONTROL_BYTES, ENVIRONMENT_PREPARATION_MAX_OWNERS,
};
pub use super::environment_progress::{
    EnvironmentBatchTiming, EnvironmentDeferReason, EnvironmentRequestStatus,
    EnvironmentSourceDiagnostics, EnvironmentUpdateDiagnostics,
};
pub use super::environment_update::EnvironmentUpdatePolicy;
#[cfg(feature = "wgpu-backend")]
pub(crate) use super::frame_graph::{HlodGraphBuffer, HlodGraphLayout};
#[cfg(feature = "wgpu-backend")]
pub(crate) use super::frame_graph::{
    SheenGraphBuffer, SheenGraphCook, SheenGraphLayout, SheenGraphRecipe, SheenGraphRecipeKind,
    SheenGraphTexture,
};
pub use super::geometry_memory::GeometryBufferMemory;
pub use super::hlod::{
    capture_hlod_source_proof, verify_hlod_source_proofs, HlodFrameDiagnostics, HlodMode,
};
pub use super::imported_material::{
    material_from_payload, material_from_payload_with_compiled_program,
    material_from_payload_with_ready_program, ImportedRenderMaterial,
};
pub use super::imported_mesh::mesh_from_model;
pub use super::imported_mesh_lod::{
    prepare_model_lods, ImportedModelLodBundle, ImportedModelLodDirectory, ImportedModelLodError,
    ImportedModelLodSource, ModelLodBindingState, ModelLodBindingStatus,
};
pub use super::lightmap_assets::{LightmapAssetError, RenderLightmapAsset};
pub use super::local_lighting::LocalLightingDiagnostics;
pub use super::local_shadows::LocalShadowDiagnostics;
pub use super::mask_coverage::validate_material_mask_coverage;
pub use super::material::{
    MaterialProgramOverride, MaterialTextureCoordinates, MaterialTextureSamplers, RenderAlphaMode,
    RenderMaterialAsset, RenderMaterialInstanceAsset, RenderMaterialOverrides,
    RenderMaterialSurface, RenderMaterialTextures, RenderMaterialValidationError,
    ResolvedRenderMaterial, TextureAddressMode, TextureMagFilter, TextureMinFilter,
    TextureSamplerDescriptor, TextureUvTransform,
};
pub use super::material_library::{CompiledMaterialLibrary, MaterialLibraryIssue};
pub use super::memory::SceneBufferMemory;
pub use super::mesh_lod::{
    validate_lod_chain_identities, MeshLodAssetCatalog, MeshLodFallback, RenderMeshLodChain,
    RenderMeshLodLevel, RenderMeshLodValidationError, ResolvedMeshLodChain,
};
pub use super::mesh_lod_memory::MeshLodBufferMemory;
pub use super::model_material::material_from_model;
pub use super::occlusion::OcclusionProducerDiagnostics;
pub use super::preparation::{
    FullGeometryPreparationDiagnostics, SceneCpuPreparationDiagnostics, SceneCpuPreparationOrigin,
    SceneCpuWorkerReceipt,
};
pub use super::resident_texture_memory::ResidentTextureMemory;
pub use super::resource_diagnostics::{
    EncodedCapacityScope, RendererResourceSnapshot, ResourceBudgetDomain, ResourceBudgetSnapshot,
    ResourceGraphSnapshot, UploadResourceSnapshot,
};
pub use super::runtime_options::{RuntimeRenderOptions, RuntimeRenderOptionsError};
pub use super::scene_assets::{validate_render_scene_assets, RenderSceneAssetsError};
pub use super::scene_msaa::SceneMsaaMode;
pub use super::scene_table_memory::SceneTableBufferMemory;
pub use super::shadow_cascades::{
    DirectionalShadowMode, ShadowCascadeSettings, ShadowCascadeSettingsError,
};
pub use super::spatial::SpatialFrameDiagnostics;
pub use super::spatial_aa::SpatialAaMode;
pub use super::spatial_maintenance::{SpatialMaintenanceMode, SpatialMaintenanceSettings};
pub use super::specular_aa::{SpecularAaMode, SpecularAaSettings, SpecularAaSettingsError};
pub use super::target_memory::FrameTargetMemory;
pub use super::temporal_aa::TemporalAaMode;
pub use super::texture_encoding::{
    MaterialTextureEncodingPolicy, MaterialTextureEncodingStatus, TextureEncodingDecision,
    TextureEncodingFallbackReason,
};
pub use super::texture_mip_usage::{
    validate_material_texture_mip_usage, RenderTextureMipUsageError,
};
pub use super::texture_residency::{
    MaterialTextureResidencyPolicy, MaterialTextureStreamingSettings,
    MaterialTextureStreamingSettingsError,
};
pub use super::texture_residency_diagnostics::{
    MaterialTextureResidencyDiagnostics, MaterialTextureResidencyStatus,
    MaterialTextureStreamingDiagnostics,
};
pub use super::timestamp_span::GpuTimestampSpan;
pub use super::timing::{
    CpuPassTiming, GpuFrameTiming, GpuKernelPhase, GpuKernelTiming, GpuPassTiming,
    GpuTimingCoverage, RenderWorkStats,
};
pub use super::upload_timing::GpuUploadWork;
pub use super::visibility_memory::VisibilityBufferMemory;

#[path = "exports/frame_graph.rs"]
mod graph_exports;
pub use super::screen_ao::{ScreenAoMode, ScreenAoSettings};
pub use graph_exports::*;

pub use super::diagnostics::LightmapFrameDiagnostics;

// 首层驻留heightfield，复用原Mesh/Actor与预算，不另建渲染器。
pub use super::terrain::{
    RenderTerrainGridAsset, TerrainGeometryChoice, TerrainGridSettings, TerrainGridSettingsError,
    TerrainPatch,
};

#[cfg(feature = "wgpu-backend")]
pub(crate) use super::scene_assets::validate_render_scene_assets_prepared;
