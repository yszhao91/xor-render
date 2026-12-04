//! 原FrameGraph公开合同；单纯统一导出，不承载图实现。
pub use super::super::frame_graph::{
    AuxiliaryDepthConvention, AuxiliaryGraphAccess, AuxiliaryGraphBuffer,
    AuxiliaryGraphBufferUsage, AuxiliaryGraphClear, AuxiliaryGraphFormat, AuxiliaryGraphLayout,
    AuxiliaryGraphRole, AuxiliaryGraphTexture, AuxiliaryGraphView, AuxiliaryResolvePolicy,
};
pub use super::super::frame_graph::{
    CompiledProductionGraph, EnvironmentBatchGraphPlan, EnvironmentBatchScope,
    EnvironmentGraphAccess, EnvironmentGraphRole, EnvironmentGraphState,
    EnvironmentInitializationProof, GeometryGraphPage, MaterialGraphLayout,
    MaterialGraphNormalMoment, MaterialGraphSurfaceSampling, MaterialGraphTexture,
    MaterialGraphTextureFormat, MeshLodGraphState, OcclusionGraphState, ProductionGraphError,
    ProductionPass, ProductionPassId, ShadowCasterGraphBuffer, ShadowCasterGraphLayout,
    ShadowCasterGraphRole, ShadowGraphFamily, MAX_OCCLUSION_GRAPH_VIEWS,
};
pub use super::super::frame_graph::{
    DrawCountGraphBuffer, DrawCountGraphLayout, DrawCountGraphSource, DrawCountGraphUsage,
};
pub use super::super::frame_graph::{
    GlassGraphBuffer, GlassGraphLayout, GlassGraphSources, GlassGraphView,
};
pub use super::super::frame_graph::{
    LocalLightDirectoryGraphLayout, LocalLightDirectoryGraphRanges, LocalLightDirectoryGraphView,
    LocalLightGraphBuffer, LocalLightGraphRange,
};
pub use super::super::frame_graph::{
    OcclusionQueryGraphLayout, OcclusionQueryGraphTexture, OcclusionQueryGraphUniform,
    OcclusionQueryGraphView,
};
pub use super::super::frame_graph::{ShadowCsmGraphBuffer, ShadowCsmGraphLayout};
pub use super::super::frame_graph::{SpatialCoarseGraphBuffer, SpatialCoarseGraphLayout};
pub use super::super::frame_graph::{
    TemporalColorGraphFormat, TemporalColorGraphLayout, TemporalColorGraphSources,
    TemporalColorGraphTexture,
};
pub use super::super::frame_graph::{
    TemporalGraphBuffer, TemporalGraphBufferUsage, TemporalGraphLayout,
};
pub use super::super::frame_graph::{TextureStreamingGraphLayout, TextureStreamingGraphTexture};

pub use super::super::frame_graph::{ScreenAoGraphLayout, ScreenAoGraphUniform, ScreenAoGraphView};

pub use super::super::frame_graph::{
    SkinningGraphBuffer, SkinningGraphJob, SkinningGraphLayout, SkinningGraphLedger,
    SkinningGraphPage,
};

// 局部影的真实array/lookup/raster目录公开合同。
pub use super::super::frame_graph::{
    LocalShadowGraphBuffer, LocalShadowGraphLayout, LocalShadowGraphTexture, LocalShadowGraphView,
};

/// 同帧捕获的实际Copy资源合同。
pub use super::super::frame_graph::output_capture::{
    OutputCaptureGraph, OutputCaptureGraphCopy, OutputCaptureGraphLayout, OutputCaptureGraphRole,
};

pub use super::super::frame_graph::{TerrainGraphBuffer, TerrainGraphLayout};
