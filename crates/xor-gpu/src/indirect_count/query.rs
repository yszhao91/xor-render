//! 只从同次请求的Adapter/Device读取冷事实；不编码native绘制或创建第二设备。
use super::{IndexedIndirectCountReason as Reason, IndexedIndirectCountSupport as Support};
use std::num::NonZeroU32;

pub(crate) fn query(
    adapter: &wgpu::Adapter,
    device: &wgpu::Device,
    actual_flags: Option<wgpu::InstanceFlags>,
) -> Support {
    if let Some(reason) = rejection(
        adapter.get_info().backend,
        device.features(),
        adapter.get_downlevel_capabilities().flags,
        actual_flags,
    ) {
        return Support::unavailable(reason);
    }
    from_vulkan_limits(vulkan_limits(adapter))
}

/// 纯合同只决定哪些实际事实仍待查询，不把合成输入当GPU能力证据。
pub(super) fn rejection(
    backend: wgpu::Backend,
    features: wgpu::Features,
    downlevel: wgpu::DownlevelFlags,
    actual_flags: Option<wgpu::InstanceFlags>,
) -> Option<Reason> {
    if actual_flags.is_none() {
        return Some(Reason::UnknownInstanceFlags);
    }
    if !features.contains(
        wgpu::Features::MULTI_DRAW_INDIRECT_COUNT | wgpu::Features::INDIRECT_FIRST_INSTANCE,
    ) {
        return Some(Reason::MissingRequestedFeatures);
    }
    if !downlevel.contains(wgpu::DownlevelFlags::INDIRECT_EXECUTION) {
        return Some(Reason::IndirectExecutionUnavailable);
    }
    match backend {
        wgpu::Backend::Vulkan => None,
        wgpu::Backend::Dx12 => Some(Reason::Dx12FirstInstanceUnavailable),
        _ => Some(Reason::UnsupportedBackend),
    }
}

/// 仅同Adapter缓存的physical属性可调用此入口；外部没有公开构造器。
pub(super) fn from_vulkan_limits(limits: Option<(bool, u32)>) -> Support {
    let Some((multi_draw, limit)) = limits else {
        return Support::unavailable(Reason::VulkanAdapterUnavailable);
    };
    if !multi_draw {
        return Support::unavailable(Reason::VulkanMultiDrawUnavailable);
    }
    let Some(max_count) = NonZeroU32::new(limit).filter(|value| value.get() > 1) else {
        return Support::unavailable(Reason::VulkanLimitTooSmall);
    };
    Support {
        max_count: Some(max_count),
        reason: Reason::Supported,
    }
}

#[cfg(target_os = "windows")]
fn vulkan_limits(adapter: &wgpu::Adapter) -> Option<(bool, u32)> {
    // 安全：工厂保留同一Adapter；guard仅借读wgpu已缓存的physical属性。
    // 不销毁/修改HAL资源，不保存裸句柄，不绕过状态追踪，也不创建Instance/Device。
    let guard = unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() }?;
    let multi_draw = guard
        .get_physical_device_features()
        .get_core()
        .multi_draw_indirect
        != 0;
    let max_count = guard
        .physical_device_capabilities()
        .properties()
        .limits
        .max_draw_indirect_count;
    Some((multi_draw, max_count))
}

#[cfg(not(target_os = "windows"))]
fn vulkan_limits(_adapter: &wgpu::Adapter) -> Option<(bool, u32)> {
    // 当前仅核对Windows构建实际编入的Vulkan路径；其他target明确保留原提交。
    None
}
