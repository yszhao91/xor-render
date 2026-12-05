//! L0共享GPU来源；只负责真实设备创建与授权能力，不拥有UI或场景渲染逻辑。
// Arc保持跨平台设备/参与者的唯一身份；Web句柄留在原页面，类型系统仍禁止跨线程传递。
#![cfg_attr(
    target_arch = "wasm32",
    allow(
        clippy::arc_with_non_send_sync,
        reason = "共享跨平台Arc身份API，不把Web GPU句柄标成Send/Sync"
    )
)]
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
#[cfg(target_arch = "wasm32")]
pub use completion::GpuWorkCompletionError;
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
