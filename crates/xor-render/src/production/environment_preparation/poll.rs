//! 完成结果与GPU Ready分开；一轮pump最多交出一个实际worker结果。
use super::{
    error::{EnvironmentPreparationDeferReason, EnvironmentPreparationError},
    handle::EnvironmentPreparationHandle,
    timings::EnvironmentPreparationTimings,
};
use crate::production::RenderEnvironmentAsset;

#[derive(Debug)]
pub struct EnvironmentPreparedResult {
    pub handle: EnvironmentPreparationHandle,
    pub asset: RenderEnvironmentAsset,
    pub timings: EnvironmentPreparationTimings,
}

#[derive(Debug)]
pub enum EnvironmentPreparationPoll {
    Idle,
    Busy,
    Prepared(EnvironmentPreparedResult),
    Deferred {
        handle: EnvironmentPreparationHandle,
        reason: EnvironmentPreparationDeferReason,
    },
    Failed {
        handle: EnvironmentPreparationHandle,
        error: EnvironmentPreparationError,
    },
    Cancelled {
        handle: EnvironmentPreparationHandle,
    },
}
