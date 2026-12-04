//! 生产后处理的关闭合同及真实附件专项的绑定身份访问。
use super::*;

impl PostBindings {
    pub(in crate::canvas_wgpu::scene) fn test_bind_groups(&self) -> Vec<wgpu::BindGroup> {
        let mut groups = vec![
            self.extract.clone(),
            self.horizontal.clone(),
            self.vertical.clone(),
            self.tonemap.clone(),
        ];
        groups.extend(self.aa.clone());
        groups
    }
}

impl PostProcessor {
    pub(in crate::canvas_wgpu::scene) fn test_uniform_owner(
        &self,
    ) -> (
        wgpu::Buffer,
        crate::canvas_wgpu::resource_budget::ResourceLease,
        u32,
    ) {
        (
            self.uniform.clone(),
            self.uniform_lease.clone(),
            self.uniform_stride,
        )
    }

    pub(in crate::canvas_wgpu::scene) fn test_optional_allocations(
        &self,
    ) -> (u64, bool, bool, u32) {
        (
            self.uniform.size(),
            self.spatial_aa.is_some(),
            self.tonemap_perceptual.is_some(),
            self.uniform_stride,
        )
    }
}
