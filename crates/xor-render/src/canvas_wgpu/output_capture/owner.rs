//! GPU句柄、紧密CPU数据和写行工作区直到最后读者/完成通知才退原费用。
use super::{channels::CanvasCaptureRequest, layout::CaptureLayout};
use crate::canvas_wgpu::{resource_budget::ResourceLease, CanvasSurfaceOutputMetadata};
use std::sync::{atomic::AtomicU64, Arc, Mutex};
pub(super) struct CaptureOwner {
    pub context: Arc<xor_gpu::GpuContext>,
    pub buffer: wgpu::Buffer,
    pub output: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub gpu_lease: ResourceLease,
    pub _cpu_lease: ResourceLease,
    pub _capacity_lease: Option<ResourceLease>,
    pub output_lease: ResourceLease,
    pub submitted: AtomicU64,
    pub encoded: Mutex<EncodedState>,
}
#[derive(Default)]
pub(super) struct EncodedState {
    pub error: Option<&'static str>,
    pub surface: bool,
    pub sdr: bool,
    pub metadata: Option<CanvasSurfaceOutputMetadata>,
    pub ids: Option<Arc<[String]>>,
    pub source_leases: Vec<ResourceLease>,
    pub graph: Option<crate::production::OutputCaptureGraph>,
}
/// 原共同帧中一次性捕获；自身不能submit，也不等待Device。
pub struct CanvasFrameCapture {
    pub(super) owner: Arc<CaptureOwner>,
    pub(super) request: CanvasCaptureRequest,
    pub(super) layout: CaptureLayout,
    pub(super) pixels: Vec<u8>,
    pub(super) work: Vec<u8>,
    pub(super) registered: bool,
    pub(super) source_graph: Option<(
        crate::production::CompiledProductionGraph,
        crate::production::ProductionRendererConfig,
    )>,
}
/// 已完成GPU读回的同帧紧密数据；CPU和写行费用保持到最后owner。
pub struct CanvasCapturedFrame {
    pub(super) owner: Arc<CaptureOwner>,
    pub(super) request: CanvasCaptureRequest,
    pub(super) layout: CaptureLayout,
    pub(super) pixels: Vec<u8>,
    pub(super) work: Vec<u8>,
}
