//! 原所有者的barriers职责；复用同一模型和执行合同。
use super::*;

/// 资源访问类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessType {
    Read,
    Write,
    ReadWrite,
}

/// 资源屏障
#[derive(Debug, Clone)]
pub struct ResourceBarrier {
    pub resource_id: u32,
    pub from_access: AccessType,
    pub to_access: AccessType,
    pub from_queue: QueueType,
    pub to_queue: QueueType,
}

impl ResourceBarrier {
    pub fn new(
        resource_id: u32,
        from_access: AccessType,
        to_access: AccessType,
        from_queue: QueueType,
        to_queue: QueueType,
    ) -> Self {
        Self {
            resource_id,
            from_access,
            to_access,
            from_queue,
            to_queue,
        }
    }

    pub fn is_queue_transition(&self) -> bool {
        self.from_queue != self.to_queue
    }

    pub fn is_write_after_read(&self) -> bool {
        matches!(self.from_access, AccessType::Read)
            && matches!(self.to_access, AccessType::Write | AccessType::ReadWrite)
    }

    pub fn is_read_after_write(&self) -> bool {
        matches!(self.from_access, AccessType::Write | AccessType::ReadWrite)
            && matches!(self.to_access, AccessType::Read)
    }
}
