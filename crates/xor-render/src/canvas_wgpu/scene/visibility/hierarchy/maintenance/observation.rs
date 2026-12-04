//! 真实Buffer/费用凭证借用，只用于综合观察，不创建历史或第二资源目录。
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::SceneRenderer};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn test_spatial_tree_owner(
        &self,
    ) -> Option<(wgpu::Buffer, ResourceLease)> {
        self.visibility
            .as_ref()?
            .scene
            .as_ref()?
            .hierarchy
            .as_ref()
            .map(|h| (h.buffer.clone(), h.lease.clone()))
    }
    pub(in crate::canvas_wgpu::scene) fn test_spatial_frame_owner(
        &self,
    ) -> Option<(wgpu::Buffer, ResourceLease, ResourceLease, [u32; 16])> {
        self.visibility.as_ref()?.spatial_frame.as_ref().map(|f| {
            (
                f.buffer.clone(),
                f.lease.clone(),
                f.source.clone(),
                f.counts,
            )
        })
    }
}
