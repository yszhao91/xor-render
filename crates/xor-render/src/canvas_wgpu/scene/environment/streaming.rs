//! 一份完整active与至多一份候选；Source真实重放和Cook独立取消分别推进。
pub(super) mod access;
mod admission;
pub(super) mod batch;
mod commit;
pub(super) mod completion;
mod encoding;
mod finish_plan;
mod graph;
mod hdr_plan;
mod idle;
mod memory;
pub(super) mod parameters;
mod plan;
mod planning;
mod request;
mod retention;
#[cfg(test)]
mod runtime_tests;
pub(super) mod state;
mod stats;
#[cfg(test)]
mod tests;
pub(super) mod types;
pub(super) mod upload_plan;

pub(super) use plan::BoundedFramePlan;
pub(super) use state::{BoundedStream, ScheduledRange};

pub(super) use plan::CandidateAction;
