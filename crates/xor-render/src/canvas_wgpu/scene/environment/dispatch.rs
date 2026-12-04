//! 构造时固定每个漫反射输出的合作方式；不足设备保持原串行Cook合同。
use super::capabilities::EnvironmentCapabilities;
use crate::canvas_wgpu::CanvasRenderError;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum DiffuseDispatch {
    #[default]
    SerialPixels,
    Workgroup64,
}

impl DiffuseDispatch {
    /// 经双后端同质量消融验收的生产策略，只看已请求Device能力且只选择一次。
    /// 枚举Default和旧测试wrapper仍串行，不能把合作额外限制变成通用Cook前提。
    pub(super) fn production_default(capabilities: &EnvironmentCapabilities) -> Self {
        if capabilities.cooperative_diffuse_supported() {
            Self::Workgroup64
        } else {
            Self::SerialPixels
        }
    }

    /// 每输出的合作invocation数；两种变体的实际工作组均为8×8。
    pub(super) fn lanes_per_output(self) -> u32 {
        match self {
            Self::SerialPixels => 1,
            Self::Workgroup64 => 64,
        }
    }

    /// 在任何资源票据准入或GPU创建前校验强制变体，不能静默换条带或降级实验。
    pub(super) fn validate(
        self,
        capabilities: &EnvironmentCapabilities,
    ) -> Result<(), CanvasRenderError> {
        if self == Self::Workgroup64 && !capabilities.cooperative_diffuse_supported() {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "64路漫反射需要已请求设备的1024B工作组内存和32维dispatch范围",
            });
        }
        Ok(())
    }

    pub(super) fn groups(self, width: u32, height: u32) -> [u32; 3] {
        match self {
            Self::SerialPixels => [width.div_ceil(8), height.div_ceil(8), 1],
            Self::Workgroup64 => [width, height, 1],
        }
    }
}
