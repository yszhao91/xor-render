//! 只观察真实生产输出；实际GPU clone必须同行携带该allocation的计费凭证。
use super::state::OcclusionProducer;
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};

pub(in crate::canvas_wgpu::scene) struct OcclusionTestView {
    pub(in crate::canvas_wgpu::scene) slot: u32,
    pub(in crate::canvas_wgpu::scene) extent: [u32; 2],
    pub(in crate::canvas_wgpu::scene) mips: Vec<[u32; 2]>,
    pub(in crate::canvas_wgpu::scene) depth: (wgpu::Texture, ResourceLease),
    pub(in crate::canvas_wgpu::scene) hzb: (wgpu::Texture, ResourceLease),
}

impl OcclusionProducer {
    pub(in crate::canvas_wgpu::scene) fn test_views(&self) -> Vec<OcclusionTestView> {
        self.views
            .iter()
            .map(|view| OcclusionTestView {
                slot: view.slot,
                extent: view.layout.extent,
                mips: view.layout.mips.clone(),
                depth: (view._depth.clone(), view.leases[0].clone()),
                hzb: (view._hzb.clone(), view.leases[1].clone()),
            })
            .collect()
    }

    pub(in crate::canvas_wgpu::scene) fn test_catalog_buffers(
        &self,
    ) -> Option<[(wgpu::Buffer, ResourceLease); 6]> {
        self.catalog
            .as_ref()
            .map(|c| std::array::from_fn(|i| (c.buffers[i].clone(), c.leases[i].clone())))
    }

    pub(in crate::canvas_wgpu::scene) fn test_budget(&self) -> ResourceBudget {
        self.budget.clone()
    }
}
