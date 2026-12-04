//! 独立有界只读诊断；生产默认feature不装配，也不建立持久缓存。
mod budget;
mod execution;
mod types;
pub(in crate::canvas_wgpu) use execution::capture;
pub use types::{
    TerrainMaterialProbeCapture, TerrainMaterialProbeQuad, TerrainMaterialProbeQuadCapture,
    TerrainMaterialProbeRequest,
};
