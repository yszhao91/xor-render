//! GPU 用逐像素的可见三角身份产生页内间接命令。深度、几何页和运动历史由原生产者持有。
mod catalog;
mod device;
mod encode;
mod program;
pub(super) use catalog::Update;
pub(super) use device::Replay;
pub(in crate::canvas_wgpu::scene) use program::Kernel;
