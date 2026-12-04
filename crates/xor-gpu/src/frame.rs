//! 同Context共同帧；提交协议与编码、参与者、回执分别归独立职责叶。
mod commands;
mod encoder;
mod error;
mod participant;
mod state;
mod submission;
#[cfg(test)]
mod tests;

pub use commands::GpuFrameCommands;
pub use encoder::GpuFrameEncoder;
pub use error::GpuFrameSubmitError;
pub use participant::{GpuFrameParticipant, GpuFrameParticipantSlot};
pub(crate) use state::ContextFrameState;
pub use submission::GpuFrameSubmission;
