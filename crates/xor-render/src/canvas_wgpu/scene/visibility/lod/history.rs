//! 实际GPU历史布局；CPU不持逐source选层镜像，历史也不进入Copy重放journal。
#[cfg(test)]
use super::LodVisibility;

pub(super) const HISTORY_BYTES: u64 = 32;

#[cfg(test)]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct LodHistoryRow {
    pub(super) owner: [u32; 4],
    pub(super) view: [u32; 4],
}

#[cfg(test)]
impl LodVisibility {
    /// 只借用实际历史Buffer；观察者如需clone必须同时持有原分配凭证。
    pub(in crate::canvas_wgpu::scene) fn test_history(&self) -> &wgpu::Buffer {
        &self.history
    }

    pub(in crate::canvas_wgpu::scene) fn test_history_params(&self) -> (&wgpu::Buffer, u64) {
        (&self.params, self.layout.stride)
    }
    /// 专项观察者同持每个实际资源与原lease，不能使旧GPU资源提前退款。
    pub(in crate::canvas_wgpu::scene) fn test_allocation_owners(
        &self,
    ) -> [(
        wgpu::Buffer,
        crate::canvas_wgpu::resource_budget::ResourceLease,
    ); 11] {
        let buffers = [
            &self.sources,
            &self.errors,
            &self.catalog,
            &self.selected,
            &self.visible,
            &self.args,
            &self.bases,
            &self.params,
            &self.selectors,
            &self.scratch,
            &self.history,
        ];
        std::array::from_fn(|index| (buffers[index].clone(), self.leases[index].clone()))
    }
}
