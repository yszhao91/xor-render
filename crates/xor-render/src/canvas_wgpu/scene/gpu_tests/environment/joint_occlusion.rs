//! 公开Canvas HDR与M1联合事务；不替换生产附件，不改变原积分或数值门禁。
use super::*;
use crate::production::{
    EnvironmentBatchScope, EnvironmentDiagnostics, EnvironmentGraphState, EnvironmentRequestStatus,
    EnvironmentUpdatePolicy, GpuFrameTiming, GpuKernelPhase, OcclusionGraphState,
    ProductionFrameDiagnostics, RenderEnvironmentAsset,
};

mod bounded;
mod comparison;
mod contracts;
mod deferred;
mod frame;
mod immediate;
mod support;
