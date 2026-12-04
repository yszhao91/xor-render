//! CPU准备错误不会安装部分资产，也不会取消已经获准的GPU候选。
use crate::production::EnvironmentAssetError;
use std::{error::Error, fmt};
use xor_asset::EnvironmentImportError;

#[derive(Debug, Clone, PartialEq)]
pub enum EnvironmentPreparationError {
    InvalidRequest(&'static str),
    CapacityOverflow,
    ControlLimit {
        required_bytes: u64,
        limit_bytes: u64,
    },
    OwnerLimit,
    HostLimit {
        required_bytes: u64,
        limit_bytes: u64,
    },
    GenerationExhausted,
    ServiceClosed,
    JobSystemUnavailable,
    WorkerPanicked,
    WorkerExitedWithoutResult,
    Import(EnvironmentImportError),
    Asset(EnvironmentAssetError),
}

impl fmt::Display for EnvironmentPreparationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequest(reason) => f.write_str(reason),
            Self::CapacityOverflow => f.write_str("HDR异步准备容量算术溢出"),
            Self::ControlLimit {
                required_bytes,
                limit_bytes,
            } => {
                write!(f, "HDR控制数据需要{required_bytes}B，上限{limit_bytes}B")
            }
            Self::OwnerLimit => f.write_str("HDR受管owner数量已达上限"),
            Self::HostLimit {
                required_bytes,
                limit_bytes,
            } => {
                write!(f, "HDR任务需要{required_bytes}B，HOST上限{limit_bytes}B")
            }
            Self::GenerationExhausted => f.write_str("HDR准备请求generation已耗尽"),
            Self::ServiceClosed => f.write_str("HDR准备服务已关闭"),
            Self::JobSystemUnavailable => f.write_str("宿主必须保持同一JobSystem强引用且未停止"),
            Self::WorkerPanicked => f.write_str("HDR准备worker发生panic，未发布资产"),
            Self::WorkerExitedWithoutResult => f.write_str("HDR准备worker退出但没有真实结果"),
            Self::Import(error) => fmt::Display::fmt(error, f),
            Self::Asset(error) => fmt::Display::fmt(error, f),
        }
    }
}
impl Error for EnvironmentPreparationError {}

/// 只因当前活owner/队列占额的延期，不能伪装成CPU资产已完成。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentPreparationDeferReason {
    CpuResident,
    OwnerLimit,
    JobQueueBusy,
    RegistryBusy,
}
