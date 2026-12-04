//! 固定count MDI的保守生产准入；特性承诺不代表任意数量只发一条HAL命令。
#[cfg(test)]
mod tests;

pub(crate) fn supported(
    backend: wgpu::Backend,
    device_features: wgpu::Features,
    downlevel: wgpu::DownlevelFlags,
    actual_flags: Option<wgpu::InstanceFlags>,
) -> bool {
    // 兼容裸Instance入口无法恢复真实flags，所有后端均保守保持旧逐draw路径。
    let Some(flags) = actual_flags else {
        return false;
    };
    if !matches!(backend, wgpu::Backend::Dx12 | wgpu::Backend::Vulkan)
        || !device_features.contains(
            wgpu::Features::MULTI_DRAW_INDIRECT_COUNT | wgpu::Features::INDIRECT_FIRST_INSTANCE,
        )
        || !downlevel.contains(wgpu::DownlevelFlags::INDIRECT_EXECUTION)
    {
        return false;
    }
    // DX12通过间接参数验证写入special constants，builtin才包含first_instance。
    backend != wgpu::Backend::Dx12 || flags.contains(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL)
}
