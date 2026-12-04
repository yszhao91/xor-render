//! 帧内非拥有的分配身份；有效期由同一容器中的凭证保证。

use super::lease::Allocation;
use std::sync::Arc;

/// 不序列化、不缓存到后续帧；数值 id 相同的不同预算域仍有不同身份。
/// 地址只用于 Eq/Hash，绝不解引用或用作 GPU 句柄。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu) struct AllocationIdentity {
    address: usize,
    local_id: u64,
}

impl AllocationIdentity {
    pub(super) fn new(allocation: &Arc<Allocation>, local_id: u64) -> Self {
        Self {
            address: Arc::as_ptr(allocation) as usize,
            local_id,
        }
    }
}
