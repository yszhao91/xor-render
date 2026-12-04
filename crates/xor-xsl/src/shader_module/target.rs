//! Naga目标能力是经验证的冷合同；不能当作设备已启用特性的证明。
use std::fmt;

/// 本接口位语义锁定的Naga版本；升级时必须重新核验能力映射和程序身份。
pub const NAGA_VERSION: &str = "29.0.1";

/// Naga29 capability位，不是wgpu Features位图；Host须从实际已请求能力投影并再次核验。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ShaderModuleTarget(u64);

impl ShaderModuleTarget {
    /// 不申请可选Naga能力的基线；不证明具体设备支持Compute或任何资源布局。
    pub const fn baseline() -> Self {
        Self(0)
    }

    /// 接收锁定Naga版本的能力位；未知位明确拒绝，不截断或自动启用所有能力。
    pub fn from_naga29_bits(bits: u64) -> Result<Self, ShaderModuleTargetError> {
        naga::valid::Capabilities::from_bits(bits)
            .map(|_| Self(bits))
            .ok_or(ShaderModuleTargetError { bits })
    }

    pub const fn naga29_bits(self) -> u64 {
        self.0
    }

    pub(crate) fn capabilities(self) -> naga::valid::Capabilities {
        naga::valid::Capabilities::from_bits(self.0).expect("目标构造时已验证所有位")
    }
}

/// 不识别的目标能力配置；不得将此错误回退为空能力后继续编译。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderModuleTargetError {
    pub bits: u64,
}
impl fmt::Display for ShaderModuleTargetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Naga{NAGA_VERSION}目标包含未知能力位：{:#x}", self.bits)
    }
}
impl std::error::Error for ShaderModuleTargetError {}
