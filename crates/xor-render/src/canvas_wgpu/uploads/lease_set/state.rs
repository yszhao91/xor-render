//! 索引容量可以复用，键和拥有者不能跨帧混用。

use crate::canvas_wgpu::resource_budget::{AllocationIdentity, ResourceLease};
use std::collections::HashMap;

pub(super) const SMALL_LEASE_LIMIT: usize = 32;
pub(super) const MAX_CACHED_INDEX_CAPACITY: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    Read(usize),
    Copy(usize),
}

/// 只有空索引能离开 FrameLeaseSet；不持 Arc，不延长预算资源寿命。
#[derive(Default)]
pub(in crate::canvas_wgpu::uploads) struct LeaseIndexCache {
    pub(super) map: HashMap<AllocationIdentity, Slot>,
}

pub(in crate::canvas_wgpu::uploads) struct FrameLeaseSet {
    // 字段按此顺序析构：先销毁非拥有键，再释放资源凭证。
    pub(super) index: Option<LeaseIndexCache>,
    pub(super) copies: Vec<ResourceLease>,
    pub(super) reads: Vec<ResourceLease>,
    pub(super) indexed: bool,
    pub(super) threshold: usize,
}

pub(in crate::canvas_wgpu::uploads) struct LeaseBatch {
    pub copies: Vec<ResourceLease>,
    pub reads: Vec<ResourceLease>,
    pub cache: Option<LeaseIndexCache>,
}

impl FrameLeaseSet {
    pub(in crate::canvas_wgpu::uploads) fn new(cache: Option<LeaseIndexCache>) -> Self {
        Self::construct(cache, SMALL_LEASE_LIMIT)
    }

    fn construct(cache: Option<LeaseIndexCache>, threshold: usize) -> Self {
        assert!(
            cache.as_ref().is_none_or(|index| index.map.is_empty()),
            "跨帧只允许复用空索引"
        );
        Self {
            index: cache,
            copies: Vec::new(),
            reads: Vec::new(),
            indexed: false,
            threshold,
        }
    }

    #[cfg(test)]
    pub(super) fn with_threshold(cache: Option<LeaseIndexCache>, threshold: usize) -> Self {
        Self::construct(cache, threshold)
    }

    pub(in crate::canvas_wgpu::uploads) fn len(&self) -> usize {
        self.copies.len() + self.reads.len()
    }

    #[cfg(test)]
    pub(super) fn index_capacity(&self) -> usize {
        self.index.as_ref().map_or(0, |index| index.map.capacity())
    }

    /// 所有键先清空，再移交 Copy/Read 的唯一拥有者；第二次调用得到空集合。
    pub(in crate::canvas_wgpu::uploads) fn take_for_finish(&mut self) -> LeaseBatch {
        self.indexed = false;
        // Small 且没有旧空容量时，完全不创建 HashMap 或初始化随机哈希器。
        let cache = self.index.take().and_then(|mut cache| {
            cache.map.clear();
            (cache.map.capacity() <= MAX_CACHED_INDEX_CAPACITY).then_some(cache)
        });
        LeaseBatch {
            copies: std::mem::take(&mut self.copies),
            reads: std::mem::take(&mut self.reads),
            cache,
        }
    }
}
