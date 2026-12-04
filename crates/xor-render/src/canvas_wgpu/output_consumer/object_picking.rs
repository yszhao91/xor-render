//! 应用对象单击的有界异步队列；不拥有业务选择集或第二渲染器。
use super::{
    CanvasObjectIdHit, CanvasObjectIdQuery, CanvasObjectIdQueryError, CanvasSurfaceOutputMetadata,
};
use crate::canvas::{CanvasPointerInput, RenderCanvasRequest};
use crate::canvas_scene::CanvasInputOutcome;
use crate::canvas_wgpu::WgpuCanvasRenderer;
use std::sync::mpsc::Receiver;

mod admission;
mod budget;
mod completion;
mod input;
mod lifecycle;
pub use input::merge_object_pick_selection;
mod consumer;
#[cfg(test)]
mod tests;

/// 真实GPU查询与显式旧光线回退分别披露；回退不算GPU命中。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasObjectPickRoute {
    Gpu,
    CpuFallback(&'static str),
}

/// 宿主仍经原CanvasInputOutcome与原ECS/CAD选择规则消费结果。
pub struct CanvasObjectPickResult {
    pub outcome: CanvasInputOutcome,
    pub route: CanvasObjectPickRoute,
}

#[derive(Clone)]
struct Request {
    sequence: u64,
    view: RenderCanvasRequest,
    camera: crate::canvas_scene::CanvasSceneCamera,
    scene_revision: u64,
    pixel: [u32; 2],
    cpu: CanvasInputOutcome,
    double_click: bool,
}
struct Encoded {
    request: Request,
    metadata: CanvasSurfaceOutputMetadata,
    query: CanvasObjectIdQuery,
    device: wgpu::Device,
}
struct InFlight {
    request: Request,
    metadata: CanvasSurfaceOutputMetadata,
    device: wgpu::Device,
    result: Receiver<Result<CanvasObjectIdHit, CanvasObjectIdQueryError>>,
}

/// 最大一个4B复制/映射在途和一个最新CPU请求；取消不放开旧映射槽。
pub struct CanvasObjectPickQueue {
    sequence: u64,
    latest: Option<Request>,
    encoded: Option<Encoded>,
    in_flight: Option<InFlight>,
    current: Option<CanvasSurfaceOutputMetadata>,
    requested_this_frame: bool,
    unavailable: Option<&'static str>,
    last_route: Option<CanvasObjectPickRoute>,
    context: Option<std::sync::Weak<xor_gpu::GpuContext>>,
    last_output_submitted: bool,
}

impl Default for CanvasObjectPickQueue {
    fn default() -> Self {
        Self {
            sequence: 0,
            latest: None,
            encoded: None,
            in_flight: None,
            current: None,
            requested_this_frame: false,
            unavailable: Some("尚未按实际Device准入"),
            last_route: None,
            context: None,
            last_output_submitted: false,
        }
    }
}
