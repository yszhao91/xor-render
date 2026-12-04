//! 原Device→Naga权限投影的唯一归属；作者Compute与Surface借同一次真实设备事实。
use super::ComputeError as Error;
use xor_xsl::shader_module::ShaderModuleTarget;
pub(super) fn available_target(context: &xor_gpu::GpuContext) -> Result<ShaderModuleTarget, Error> {
    context
        .ensure_available()
        .map_err(|e| Error::DeviceLost(e.to_string()))?;
    device_target(context.device(), context.downlevel_capabilities().flags)
}
/// 旧裸Device入口没有Adapter事实，只能明确传empty downlevel；不是实际Adapter能力证明。
pub(super) fn device_target(
    device: &wgpu::Device,
    downlevel: wgpu::DownlevelFlags,
) -> Result<ShaderModuleTarget, Error> {
    let caps = wgpu_naga_bridge::features_to_naga_capabilities(device.features(), downlevel);
    ShaderModuleTarget::from_naga29_bits(caps.bits()).map_err(|e| Error::Unsupported(e.to_string()))
}
