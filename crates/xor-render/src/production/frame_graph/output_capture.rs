//! 末置输出Copy的实际子资源/Buffer范围；从同帧原图派生，不替换常驻Scene图。
mod access;
mod api;
mod layout;
pub use layout::{OutputCaptureGraphCopy, OutputCaptureGraphLayout, OutputCaptureGraphRole};
/// 捕获帧的完整生产图及真实Copy目录；目录不持GPU句柄，owner由捕获票据保留。
pub struct OutputCaptureGraph {
    pub(crate) graph: crate::RenderGraph,
    pub(crate) passes: Vec<super::ProductionPass>,
    pub(crate) layout: OutputCaptureGraphLayout,
}
impl OutputCaptureGraph {
    pub fn passes(&self) -> &[super::ProductionPass] {
        &self.passes
    }
    pub fn layout(&self) -> &OutputCaptureGraphLayout {
        &self.layout
    }
    pub fn graph(&self) -> &crate::RenderGraph {
        &self.graph
    }
}
