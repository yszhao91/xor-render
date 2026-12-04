//! 保留真实请求错误，宿主边界自行映射既有UI错误类型。
use std::{error::Error, fmt};

/// 封闭GPU工厂的Adapter或Device请求失败。
#[derive(Debug)]
pub enum GpuContextError {
    /// 声明的Shader能力依赖缺少随程序部署的本机编译器。
    ShaderCompiler(String),
    RequestAdapter(wgpu::RequestAdapterError),
    RequestDevice(wgpu::RequestDeviceError),
}

impl fmt::Display for GpuContextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShaderCompiler(error) => write!(formatter, "共享GPU编译器依赖不可用：{error}"),
            Self::RequestAdapter(error) => write!(formatter, "请求共享GPU适配器失败：{error}"),
            Self::RequestDevice(error) => write!(formatter, "请求共享GPU设备失败：{error}"),
        }
    }
}

impl Error for GpuContextError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::ShaderCompiler(_) => None,
            Self::RequestAdapter(error) => Some(error),
            Self::RequestDevice(error) => Some(error),
        }
    }
}
