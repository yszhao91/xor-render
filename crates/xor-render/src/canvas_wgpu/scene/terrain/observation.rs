//! 只观察三份实际GPU分配与同账本票据，不生成第二地形状态。
use super::TerrainVisibility;
use crate::canvas_wgpu::resource_budget::ResourceLease;
impl TerrainVisibility {
    pub(in crate::canvas_wgpu::scene) fn test_owners(&self) -> [(wgpu::Buffer, ResourceLease); 3] {
        std::array::from_fn(|i| (self.buffers[i].clone(), self.leases[i].clone()))
    }
}
