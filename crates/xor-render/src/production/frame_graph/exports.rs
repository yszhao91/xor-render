//! 生产FrameGraph公开数据目录；实际实现仍归原各域模块。
pub use super::auxiliary::{
    AuxiliaryDepthConvention, AuxiliaryGraphAccess, AuxiliaryGraphBuffer,
    AuxiliaryGraphBufferUsage, AuxiliaryGraphClear, AuxiliaryGraphFormat, AuxiliaryGraphLayout,
    AuxiliaryGraphRole, AuxiliaryGraphTexture, AuxiliaryGraphView, AuxiliaryResolvePolicy,
};
pub use super::draw_count::{
    DrawCountGraphBuffer, DrawCountGraphLayout, DrawCountGraphSource, DrawCountGraphUsage,
};
pub use super::environment_batch::{
    EnvironmentBatchGraphPlan, EnvironmentBatchScope, EnvironmentGraphAccess, EnvironmentGraphRole,
    EnvironmentInitializationProof,
};
pub use super::errors::ProductionGraphError;
pub use super::geometry::GeometryGraphPage;
pub use super::glass::{GlassGraphBuffer, GlassGraphLayout, GlassGraphSources, GlassGraphView};
#[cfg_attr(
    not(feature = "wgpu-backend"),
    allow(
        unused_imports,
        reason = "保留HLOD布局配套的缓冲数据类型，GPU消费者按feature编译"
    )
)]
pub use super::hlod::HlodGraphBuffer;
pub use super::hlod::HlodGraphLayout;
pub use super::light_directory::{
    LocalLightDirectoryGraphLayout, LocalLightDirectoryGraphRanges, LocalLightDirectoryGraphView,
    LocalLightGraphBuffer, LocalLightGraphRange,
};
pub use super::local_shadows::{
    LocalShadowGraphBuffer, LocalShadowGraphLayout, LocalShadowGraphTexture, LocalShadowGraphView,
};
pub use super::materials::{
    MaterialGraphLayout, MaterialGraphNormalMoment, MaterialGraphSurfaceSampling,
    MaterialGraphTexture, MaterialGraphTextureFormat,
};
pub use super::occlusion_query::{
    OcclusionQueryGraphLayout, OcclusionQueryGraphTexture, OcclusionQueryGraphUniform,
    OcclusionQueryGraphView,
};
pub use super::screen_ao::{ScreenAoGraphLayout, ScreenAoGraphUniform, ScreenAoGraphView};
pub use super::shadow_casters::{
    ShadowCasterGraphBuffer, ShadowCasterGraphLayout, ShadowCasterGraphRole,
};
pub use super::shadow_csm::{ShadowCsmGraphBuffer, ShadowCsmGraphLayout};
pub use super::shadows::ShadowGraphFamily;
pub use super::skinning::{
    SkinningGraphBuffer, SkinningGraphJob, SkinningGraphLayout, SkinningGraphLedger,
    SkinningGraphPage,
};
pub use super::spatial_coarse::{SpatialCoarseGraphBuffer, SpatialCoarseGraphLayout};
pub use super::temporal::{
    TemporalColorGraphFormat, TemporalColorGraphLayout, TemporalColorGraphSources,
    TemporalColorGraphTexture, TemporalGraphBuffer, TemporalGraphBufferUsage, TemporalGraphLayout,
};
pub use super::terrain::{TerrainGraphBuffer, TerrainGraphLayout};
pub use super::texture_streaming::{TextureStreamingGraphLayout, TextureStreamingGraphTexture};
pub use super::types::{
    CompiledProductionGraph, EnvironmentGraphState, MeshLodGraphState, OcclusionGraphState,
    ProductionPass, ProductionPassId, MAX_OCCLUSION_GRAPH_VIEWS,
};
