//! 单Scene HDR作者域；不持IR/Device/独立submit，所有费用沿原Scene账本。
mod bindings;
mod encoding;
mod graph;
mod plan;
mod uniform;
use crate::canvas_wgpu::{compute::PreparedGraphicsProgram, scene::targets::AttachmentAllocation};
use std::sync::Arc;
#[derive(Clone)]
pub(in crate::canvas_wgpu) struct PreparedScenePost {
    digest: [u8; 32],
    program: PreparedGraphicsProgram,
}
#[derive(Default)]
pub(in crate::canvas_wgpu) struct AuthorPostState {
    program: Option<PreparedScenePost>,
    uniform: Option<Arc<uniform::ViewUniform>>,
    output: Option<Arc<AttachmentAllocation>>,
    bindings: Option<bindings::AuthorPostBindings>,
}
pub(in crate::canvas_wgpu) use plan::AuthorPostPlan;

impl AuthorPostState {
    pub(in crate::canvas_wgpu::scene) fn output_allocation(
        &self,
    ) -> Option<&Arc<AttachmentAllocation>> {
        self.output.as_ref()
    }
}
