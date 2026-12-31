//! 仅在真实提交之后移交探针图的原分配凭证。
use super::SceneRenderer;
use crate::canvas_wgpu::resource_budget::ResourceLease;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn commit_reflection_probe_graph_owners(
        &mut self,
        owners: Vec<ResourceLease>,
    ) {
        self.environment.commit_probe_graph_owners(owners);
    }
}
