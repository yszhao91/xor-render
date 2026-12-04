//! 原Scene持本帧真实bank/静态绑定；submitted历史存于原Temporal参与者，不另立manager。
use super::ownership::{WindBank, WindCandidate};
use crate::canvas_wgpu::scene::instance_binding::SceneBindGroup;
use std::sync::Arc;
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct WindState {
    pub bank: Option<Arc<WindBank>>,
    pub pending: Option<WindCandidate>,
    pub bindings: Vec<Vec<SceneBindGroup>>,
    pub graph_owners: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
}
