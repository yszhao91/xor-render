//! L0共享GPU来源；只负责真实设备创建与授权能力，不拥有UI或场景渲染逻辑。
mod blit;
mod compiler;
mod completion;
mod context;
mod device_loss;
#[cfg(all(windows, target_arch = "x86_64"))]
mod dxc_deployment;
mod error;
mod error_scope;
mod format;
mod frame;
mod indirect;
mod indirect_count;
mod instance;

pub use blit::GpuTextureBlit;
pub use compiler::shader_instance_descriptor;
pub use completion::{on_encoder_work_done, on_queue_work_done};
pub use context::GpuContext;
pub use device_loss::GpuDeviceLostInfo;
#[cfg(all(windows, target_arch = "x86_64"))]
pub use dxc_deployment::read_deployed_dxc;
pub use error::GpuContextError;
pub use error_scope::{GpuErrorScope, GpuValidationError};
pub use indirect_count::{IndexedIndirectCountReason, IndexedIndirectCountSupport};
pub use instance::GpuInstance;

pub use frame::{
    GpuFrameCommands, GpuFrameEncoder, GpuFrameParticipant, GpuFrameParticipantSlot,
    GpuFrameSubmission, GpuFrameSubmitError,
};
