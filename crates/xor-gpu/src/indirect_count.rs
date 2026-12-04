//! GPU决定绘制条数的冷准入；不把fixed MDI特性承诺冒充Count正确性。
mod query;
#[cfg(test)]
mod tests;

use std::num::NonZeroU32;

/// 同一实际Context的Count能力快照；只能由私有工厂产生，复制不建立新设备域。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedIndirectCountSupport {
    max_count: Option<NonZeroU32>,
    reason: IndexedIndirectCountReason,
}

impl IndexedIndirectCountSupport {
    /// 获准的每次最大命令数，至少为2；不是GPU活动条目数或性能结果。
    pub const fn max_count(self) -> Option<NonZeroU32> {
        self.max_count
    }

    /// 返回实际工厂判断；预算、目录和帧执行仍由渲染器另行严格准入。
    pub const fn reason(self) -> IndexedIndirectCountReason {
        self.reason
    }

    fn unavailable(reason: IndexedIndirectCountReason) -> Self {
        Self {
            max_count: None,
            reason,
        }
    }
}

/// Count的事实原因；不携带后端句柄，也不允许调用者构造支持证明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexedIndirectCountReason {
    /// 同一owned设备已获准，最大值来自实际Vulkan物理设备。
    Supported,
    /// 裸Instance兼容入口不能恢复实际创建flags。
    UnknownInstanceFlags,
    /// 首批只开放经过固定版本源码核对的Vulkan路径。
    UnsupportedBackend,
    /// 实际Device没有一起启用COUNT和FIRST_INSTANCE。
    MissingRequestedFeatures,
    /// 实际Adapter缺少间接执行合同。
    IndirectExecutionUnavailable,
    /// 当前DX12 Count不走fixed间接验证，缺少逐条实例起点补偿。
    Dx12FirstInstanceUnavailable,
    /// 当前构建或实际Adapter没有可读取的Vulkan能力guard。
    VulkanAdapterUnavailable,
    /// 同一物理设备没有核心多绘制能力，不能猜测批次上限。
    VulkanMultiDrawUnavailable,
    /// 实际上限不超过1，不作为多命令Count能力发布。
    VulkanLimitTooSmall,
}

impl IndexedIndirectCountReason {
    /// 稳定机器原因；不依赖Debug文案或本机设备名称。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Supported => "supported",
            Self::UnknownInstanceFlags => "unknown_instance_flags",
            Self::UnsupportedBackend => "unsupported_backend",
            Self::MissingRequestedFeatures => "missing_requested_features",
            Self::IndirectExecutionUnavailable => "indirect_execution_unavailable",
            Self::Dx12FirstInstanceUnavailable => "dx12_first_instance_unavailable",
            Self::VulkanAdapterUnavailable => "vulkan_adapter_unavailable",
            Self::VulkanMultiDrawUnavailable => "vulkan_multi_draw_unavailable",
            Self::VulkanLimitTooSmall => "vulkan_limit_too_small",
        }
    }

    /// 产品沿同一原因说明回退，不自行重新判断设备或宣称GPU已经执行。
    pub const fn message(self) -> &'static str {
        match self {
            Self::Supported => "实际设备已获准GPU绘制条数压缩，目录和预算仍须准入",
            Self::UnknownInstanceFlags => "实例创建选项未知，GPU绘制条数压缩未获准",
            Self::UnsupportedBackend => "当前后端尚未获准GPU绘制条数压缩",
            Self::MissingRequestedFeatures => "实际设备未同时启用间接多绘制计数与首实例特性",
            Self::IndirectExecutionUnavailable => "实际设备缺少间接执行能力",
            Self::Dx12FirstInstanceUnavailable => "当前DX12计数绘制的首实例补偿尚未闭合",
            Self::VulkanAdapterUnavailable => "无法读取同一Vulkan设备的实际多绘制上限",
            Self::VulkanMultiDrawUnavailable => "实际Vulkan设备缺少核心多绘制能力",
            Self::VulkanLimitTooSmall => "实际Vulkan多绘制上限不超过1，GPU绘制条数压缩未获准",
        }
    }
}

pub(crate) use query::query;
