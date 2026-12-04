//! 纯CPU合同不能替代设备图像/能量与时间门禁，测试不创建Adapter或Device。
mod capabilities;
mod cooperative;
mod layout;
mod lifetime;
mod planning;
mod projection;
mod recipes;
mod solid_angle;

use super::capabilities::EnvironmentCapabilities;

fn capabilities() -> EnvironmentCapabilities {
    EnvironmentCapabilities::new(wgpu::Limits::default(), wgpu::Features::empty())
}
