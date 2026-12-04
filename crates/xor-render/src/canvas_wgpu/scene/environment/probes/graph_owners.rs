//! 已获准图始终保实际凭证；NoRender不替换其owner。
use super::super::state::EnvironmentState;
use crate::canvas_wgpu::resource_budget::ResourceLease;
impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn probe_graph_owners(&self) -> &[ResourceLease] {
        &self.probes.graph_owners
    }
    pub(in crate::canvas_wgpu) fn commit_probe_graph_owners(&mut self, owners: Vec<ResourceLease>) {
        self.probes.graph_owners = owners;
    }
}
