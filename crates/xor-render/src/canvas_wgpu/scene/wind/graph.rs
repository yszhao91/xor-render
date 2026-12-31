//! 图缓存和真实G0保同slab票据；NoRender不清旧owner，也不新增Copy。
use super::ownership::WindFramePlan;
use crate::{
    canvas_wgpu::{resource_budget::ResourceLease, scene::SceneRenderer},
    production::WindGraphBuffer,
};
impl WindFramePlan {
    pub(in crate::canvas_wgpu::scene) fn graph_lease(&self) -> Option<&ResourceLease> {
        self.lease.as_ref()
    }
    pub(in crate::canvas_wgpu::scene) fn graph_buffer(&self) -> Option<WindGraphBuffer> {
        self.lease.as_ref().map(|l| WindGraphBuffer {
            allocation_id: l.id(),
            logical_bytes: l.bytes(),
            stride: self.stride,
            recipes: self.recipes.len() as u32,
        })
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn commit_wind_graph_owners(&mut self, owners: Vec<ResourceLease>) {
        assert!(self.graph.wind_layout().is_none_or(|b| owners.len() == 1
            && owners[0].id() == b.allocation_id
            && owners[0].bytes() == b.logical_bytes));
        self.wind.graph_owners = owners;
    }
}
