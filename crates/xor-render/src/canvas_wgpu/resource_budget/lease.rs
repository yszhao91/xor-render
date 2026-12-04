//! 一次实际分配只有一个收费身份；别名和命令引用共享它。
use super::{account::Account, identity::AllocationIdentity};
use std::sync::Arc;

#[derive(Debug)]
pub(super) struct Allocation {
    account: Arc<Account>,
    id: u64,
    bytes: u64,
}

impl Drop for Allocation {
    fn drop(&mut self) {
        self.account.release(self.bytes);
    }
}

/// 仅持有计费元数据；不会通过观察资源创建新的GPU强引用或注册表泄漏。
#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct ResourceLease {
    pub(super) allocation: Arc<Allocation>,
}

impl ResourceLease {
    pub(super) fn new(account: Arc<Account>, id: u64, bytes: u64) -> Self {
        Self {
            allocation: Arc::new(Allocation { account, id, bytes }),
        }
    }

    /// 本预算域内唯一的分配身份；不能用作资产或跨预算域身份。
    pub(in crate::canvas_wgpu) fn id(&self) -> u64 {
        self.allocation.id
    }

    pub(in crate::canvas_wgpu) fn bytes(&self) -> u64 {
        self.allocation.bytes
    }

    /// 凭证对象身份用于帧内去重，避免不同预算域的数值id碰撞。
    pub(in crate::canvas_wgpu) fn same_allocation(&self, other: &Self) -> bool {
        self.id() == other.id() && Arc::ptr_eq(&self.allocation, &other.allocation)
    }

    /// 非拥有身份只能在同时保留本 Allocation 凭证的容器中使用。
    pub(in crate::canvas_wgpu) fn allocation_identity(&self) -> AllocationIdentity {
        AllocationIdentity::new(&self.allocation, self.id())
    }

    /// 仅供附件池确认退役：任何绑定、编码读者或观察者仍持票据时都不可复用。
    pub(in crate::canvas_wgpu) fn is_exclusively_owned(&self) -> bool {
        Arc::strong_count(&self.allocation) == 1
    }

    /// 专项验证帧内去重；不向生产诊断暴露不稳定的引用计数。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn reference_count(&self) -> usize {
        Arc::strong_count(&self.allocation)
    }
}
