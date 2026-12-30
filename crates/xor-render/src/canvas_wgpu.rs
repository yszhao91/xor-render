//! 基于 wgpu 的共享帧 Canvas 场景渲染器。

use crate::canvas::CanvasPointerInput;
use crate::canvas_scene::{
    CanvasCameraCommand, CanvasDisplayStyle, CanvasGizmoMode, CanvasInputOutcome,
    CanvasInteractionMode, CanvasSceneCamera, CanvasSceneSnapshot,
};
use crate::production::{
    ProductionFrameDiagnostics, ProductionRendererConfig, RenderAssetSnapshot,
};
use std::collections::{HashMap, HashSet};

mod compute;
pub use compute::{
    ComputeAddressMode, ComputeBinding, ComputeBindingResource, ComputeBufferInput,
    ComputeBufferKind, ComputeDispatchRequest, ComputeError, ComputeExecutionPlan,
    ComputeFilterMode, ComputeProgramRequest, ComputeReadRange, ComputeReadback,
    ComputeReadbackBuffer, ComputeReadbackTexture, ComputeSamplerInput, ComputeTextureDimension,
    ComputeTextureFormat, ComputeTextureInput, ComputeTextureReadRange, ComputeTextureView,
    ComputeTextureViewDimension, ComputeTicket, FullscreenExecutionPlan, FullscreenPassRequest,
    FullscreenProgramRequest, FullscreenSequenceRequest, GraphicsCompare, GraphicsDepthState,
    GraphicsDraw, GraphicsDrawKind, GraphicsExecutionPlan, GraphicsIndexFormat,
    GraphicsPassRequest, GraphicsProgramRequest, GraphicsSequenceRequest, GraphicsVertexAttribute,
    GraphicsVertexBinding, GraphicsVertexFormat, GraphicsVertexLayout, PreparedComputeProgram,
    PreparedFullscreenProgram, PreparedGraphicsProgram, ShaderResourceInputs,
};
mod async_support;
mod camera;
mod device_context;
mod error;
mod frame;
mod guides;
pub use error::CanvasRenderError;
mod framing;
mod interaction;
mod output_capture;
mod primitive_geometry;
pub use output_capture::{
    CanvasCaptureChannels, CanvasCaptureError, CanvasCaptureRequest, CanvasCapturedFrame,
    CanvasFrameCapture,
};
mod output_consumer;
pub use output_consumer::{
    merge_object_pick_selection, CanvasDepthConvention, CanvasMotionVectorConvention,
    CanvasObjectIdHit, CanvasObjectIdQuery, CanvasObjectIdQueryError, CanvasObjectPickQueue,
    CanvasObjectPickResult, CanvasObjectPickRoute, CanvasSurfaceOutputMetadata,
    CanvasSurfacePositionError, CanvasSurfaceResolve, WgpuCanvasOutputConsumer,
    WgpuCanvasSurfaceOutput,
};
mod scene;
pub use scene::cpu_preparation::{PreparedSceneCpu, SceneCpuMetadataLease, SceneCpuProfile};
pub use scene::lod_readback::LodSubmissionStats;
mod scene_sync;
mod scene_updates;
mod semantic_target;
mod shader_target;
pub use scene_sync::CanvasSceneSync;
mod resource_budget;
mod transforms;
mod uploads;
mod views;
pub(crate) use transforms::{object_transform, transform_point};

use camera::OrbitCamera;
use interaction::SceneInteractionController;
use scene::SceneRenderer;

mod facade;
pub use facade::CanvasWorldCancellation;
mod initialization;
#[cfg(feature = "gpu-diagnostics")]
mod material_probe;
mod state;
#[cfg(feature = "gpu-diagnostics")]
pub use material_probe::{
    TerrainMaterialProbeCapture, TerrainMaterialProbeQuad, TerrainMaterialProbeQuadCapture,
    TerrainMaterialProbeRequest,
};
mod view_interaction;
pub use state::{WgpuCanvasAttachments, WgpuCanvasRenderer, WgpuCanvasTarget};
#[cfg(test)]
mod preparation_test_observation;
#[cfg(test)]
pub(crate) use preparation_test_observation::EnvironmentPreparationGpuOutputs;
