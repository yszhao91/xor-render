//! 哈希只决定位置查找；命令和日志顺序仍由原有 Vec 决定。

use super::{FrameLeaseSet, Slot};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::collections::hash_map::Entry;

impl FrameLeaseSet {
    pub(super) fn retain_indexed_read(&mut self, lease: ResourceLease) {
        let key = lease.allocation_identity();
        let map = &mut self.index.as_mut().unwrap().map;
        if let Entry::Vacant(entry) = map.entry(key) {
            let index = self.reads.len();
            self.reads.push(lease);
            entry.insert(Slot::Read(index));
        }
    }

    pub(super) fn retain_indexed_copy(&mut self, lease: ResourceLease) {
        let key = lease.allocation_identity();
        let map = &mut self.index.as_mut().unwrap().map;
        match map.get(&key).copied() {
            Some(Slot::Copy(index)) => {
                debug_assert!(self.copies[index].same_allocation(&lease));
                return;
            }
            Some(Slot::Read(index)) => {
                // 传入凭证保证移除旧 Read 时 Allocation 仍存活。
                self.reads.swap_remove(index);
                if let Some(moved) = self.reads.get(index) {
                    // swap_remove 把末尾身份移到 index；其旧 Slot 必须一起修正。
                    *map.get_mut(&moved.allocation_identity()).unwrap() = Slot::Read(index);
                }
            }
            None => {}
        }
        let index = self.copies.len();
        self.copies.push(lease);
        map.insert(key, Slot::Copy(index));
    }
}
