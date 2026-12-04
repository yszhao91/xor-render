//! 同一真实array/三票据/Compute目录观察，句柄与收费始终成对保留。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceLease;
impl LocalShadowLightingSnapshot {
    pub(in crate::canvas_wgpu::scene) fn test_texture(&self) -> &wgpu::Texture {
        &self.owner.texture
    }
    pub(in crate::canvas_wgpu::scene) fn test_all_leases(&self) -> [ResourceLease; 3] {
        self.owner.leases.clone()
    }
}
impl LocalShadowState {
    pub(in crate::canvas_wgpu::scene) fn test_caster_resources(
        &self,
    ) -> Option<Vec<(wgpu::Buffer, ResourceLease)>> {
        self.casters.as_ref().map(|c| c.test_resources())
    }
}
