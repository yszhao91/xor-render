//! 消融参考保留 E34 原始两组 Vec 算法；不使用候选索引或简化整数票据。

use crate::canvas_wgpu::resource_budget::ResourceLease;

#[derive(Default)]
pub(super) struct LinearBaseline {
    pub copies: Vec<ResourceLease>,
    pub reads: Vec<ResourceLease>,
}

impl LinearBaseline {
    pub fn retain_copy(&mut self, lease: ResourceLease) {
        if !self.copies.iter().any(|old| old.same_allocation(&lease)) {
            if let Some(index) = self
                .reads
                .iter()
                .position(|old| old.same_allocation(&lease))
            {
                self.reads.swap_remove(index);
            }
            self.copies.push(lease);
        }
    }

    pub fn retain_read(&mut self, lease: ResourceLease) {
        if !self
            .copies
            .iter()
            .chain(&self.reads)
            .any(|old| old.same_allocation(&lease))
        {
            self.reads.push(lease);
        }
    }

    pub fn take_for_finish(&mut self) -> (Vec<ResourceLease>, Vec<ResourceLease>) {
        (
            std::mem::take(&mut self.copies),
            std::mem::take(&mut self.reads),
        )
    }
}
