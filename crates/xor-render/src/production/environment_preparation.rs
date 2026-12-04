//! 有界HDR CPU准备：使用宿主注入的抽象执行器，GPU准入仍由现有渲染事务负责。
mod config;
mod control;
mod diagnostics;
mod dispatch;
mod error;
mod failure;
mod handle;
mod mailbox;
pub(in crate::production) mod memory;
mod memory_error;
mod poll;
mod pump;
mod request;
mod reservation;
mod retirement;
mod service;
mod status;
mod timings;
mod worker;

pub use config::{
    EnvironmentPreparationConfig, ENVIRONMENT_PREPARATION_CONTROL_BYTES,
    ENVIRONMENT_PREPARATION_MAX_OWNERS,
};
pub use diagnostics::EnvironmentPreparationDiagnostics;
pub use error::{EnvironmentPreparationDeferReason, EnvironmentPreparationError};
pub use handle::EnvironmentPreparationHandle;
pub use poll::{EnvironmentPreparationPoll, EnvironmentPreparedResult};
pub use request::EnvironmentPrepareRequest;
pub use service::EnvironmentPreparationService;
pub use status::EnvironmentPreparationStage;
pub use timings::EnvironmentPreparationTimings;

#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod tests;
