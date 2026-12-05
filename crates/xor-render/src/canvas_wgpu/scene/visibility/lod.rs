//! 独立source/candidate/visible域的GPU LOD；不改变持久对象身份或旧可见性扫描合同。
mod abi;
mod bindings;
mod draw;
mod execution;
mod history;
mod layout;
mod params;
pub(in crate::canvas_wgpu::scene) mod pipelines;
mod plan;
mod resources;
pub(in crate::canvas_wgpu::scene) mod shader_source;
mod terrain;
#[cfg(test)]
mod tests;
mod validation;
mod view_history;

pub(in crate::canvas_wgpu::scene) use abi::{
    LodBinInput, LodCatalogInput, LodError, LodSource, TERRAIN_CHOICE_BIT,
};
pub(in crate::canvas_wgpu::scene) use bindings::{LodFrameBindings, LodInputBuffers};
pub(in crate::canvas_wgpu::scene) use execution::LodPhase;
pub(in crate::canvas_wgpu::scene) use params::LodViewParams;
pub(in crate::canvas_wgpu::scene) use pipelines::{LodCapabilities, LodPipelines};
pub(in crate::canvas_wgpu::scene) use plan::{LodResourcePlan, budget_error};
pub(in crate::canvas_wgpu::scene) use resources::LodVisibility;
pub(in crate::canvas_wgpu::scene) use view_history::{
    HistoryViewToken, LodViewHistory, LodViewHistoryPlan,
};
