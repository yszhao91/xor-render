//! 状态只代表CPU工作；取消请求与真实worker退出明确分开。
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EnvironmentPreparationStage {
    Queued,
    Probe,
    FileReadAndDecode,
    AssetPreparation,
    PreparedCpu,
    Deferred,
    Failed,
    Cancelled,
}

pub(super) struct Stage(AtomicU8);
impl Stage {
    pub(super) fn new() -> Self {
        Self(AtomicU8::new(EnvironmentPreparationStage::Queued as u8))
    }
    pub(super) fn set(&self, value: EnvironmentPreparationStage) {
        self.0.store(value as u8, Ordering::Release);
    }
    pub(super) fn get(&self) -> EnvironmentPreparationStage {
        match self.0.load(Ordering::Acquire) {
            0 => EnvironmentPreparationStage::Queued,
            1 => EnvironmentPreparationStage::Probe,
            2 => EnvironmentPreparationStage::FileReadAndDecode,
            3 => EnvironmentPreparationStage::AssetPreparation,
            4 => EnvironmentPreparationStage::PreparedCpu,
            5 => EnvironmentPreparationStage::Deferred,
            6 => EnvironmentPreparationStage::Failed,
            _ => EnvironmentPreparationStage::Cancelled,
        }
    }
}
