//! 小真实HDR/共享任务线程合同；不是原生事件循环性能或GPU验收。
mod budget;
mod control;
mod experiment;
#[cfg(feature = "wgpu-backend")]
mod gpu;
mod lifecycle;
mod preparation;
pub(super) mod support;
