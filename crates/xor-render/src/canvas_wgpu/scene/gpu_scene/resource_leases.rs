//! 绑定缓存必须与实际输入Buffer同时借出同allocation凭证，不能只记当前版本。
use super::GpuSceneTables;
use crate::canvas_wgpu::resource_budget::ResourceLease;

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn storage_leases(&self) -> [&ResourceLease; 4] {
        [
            &self.transforms.lease,
            &self.appearances.lease,
            &self.references.lease,
            &self.metadata.lease,
        ]
    }

    pub(in crate::canvas_wgpu::scene) fn material_lease(&self) -> &ResourceLease {
        &self.materials.lease
    }

    pub(in crate::canvas_wgpu::scene) fn bounds_lease(&self) -> Option<&ResourceLease> {
        self.bounds.as_ref().map(|b| &b.table.lease)
    }
}
