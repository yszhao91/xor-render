//! 小集合保持原始 Vec 语义；只在真正新增身份超过阈值时建立索引。

use super::{FrameLeaseSet, Slot};
use crate::canvas_wgpu::resource_budget::ResourceLease;

impl FrameLeaseSet {
    /// Copy 优先于 Read；同帧升级后仅 Copy 日志持有一份别名。
    pub(in crate::canvas_wgpu::uploads) fn retain_copy(&mut self, lease: ResourceLease) {
        if self.indexed {
            self.retain_indexed_copy(lease);
            return;
        }
        if self.copies.iter().any(|old| old.same_allocation(&lease)) {
            return;
        }
        if let Some(index) = self
            .reads
            .iter()
            .position(|old| old.same_allocation(&lease))
        {
            self.reads.swap_remove(index);
            self.copies.push(lease);
        } else if self.len() < self.threshold {
            self.copies.push(lease);
        } else {
            self.enable_index();
            self.retain_indexed_copy(lease);
        }
    }

    /// 只登记实际绑定的资源，Read 不会覆盖已有 Copy 依赖。
    pub(in crate::canvas_wgpu::uploads) fn retain_read(&mut self, lease: ResourceLease) {
        if self.indexed {
            self.retain_indexed_read(lease);
            return;
        }
        if self
            .copies
            .iter()
            .chain(&self.reads)
            .any(|old| old.same_allocation(&lease))
        {
            return;
        }
        if self.len() < self.threshold {
            self.reads.push(lease);
        } else {
            self.enable_index();
            self.retain_indexed_read(lease);
        }
    }

    fn enable_index(&mut self) {
        let reserve = self.len().saturating_add(1);
        let directory = self.index.get_or_insert_with(Default::default);
        debug_assert!(directory.map.is_empty());
        directory.map.reserve(reserve);
        for (index, lease) in self.copies.iter().enumerate() {
            directory
                .map
                .insert(lease.allocation_identity(), Slot::Copy(index));
        }
        for (index, lease) in self.reads.iter().enumerate() {
            directory
                .map
                .insert(lease.allocation_identity(), Slot::Read(index));
        }
        self.indexed = true;
    }
}
