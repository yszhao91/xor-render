//! 提交前纯拒绝原因；不把CPU回执当GPU完成或异步验证成功。
use std::{error::Error, fmt};

/// 共同帧未提交；失败不会发布任何参与者的上一帧状态。
#[derive(Debug, PartialEq, Eq)]
pub enum GpuFrameSubmitError {
    /// 封套不属于执行提交的同一工厂Context。
    ContextMismatch,
    /// 真实callback已报告该Context设备失效；未提交、未发布previous。
    DeviceLost(crate::GpuDeviceLostInfo),
    /// 一个owner不能在同一帧重复登记。
    DuplicateParticipant,
    /// claim后未成功安装，或者该槽被丢弃。
    UninstalledParticipant,
    /// 更晚的同owner帧已经提交，旧帧不得倒退上一帧。
    ParticipantAlreadySubmitted { claim: u64, last_submitted: u64 },
    /// 单调序号不允许回绕。
    SequenceExhausted,
    /// 私有同步状态曾在panic中损坏，保守拒绝整帧。
    StatePoisoned,
    /// 参与者保留明确的准备失败原因。
    Preparation(String),
}
impl fmt::Display for GpuFrameSubmitError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceLost(info) => info.fmt(out),
            Self::ContextMismatch => out.write_str("共同帧来自不同GPU Context"),
            Self::DuplicateParticipant => out.write_str("同一owner在共同帧中重复登记"),
            Self::UninstalledParticipant => out.write_str("共同帧参与者槽尚未安装或已取消"),
            Self::ParticipantAlreadySubmitted {
                claim,
                last_submitted,
            } => {
                write!(out, "参与者提交倒序：本帧{claim}，已提交{last_submitted}")
            }
            Self::SequenceExhausted => out.write_str("共同帧单调序号已耗尽"),
            Self::StatePoisoned => out.write_str("共同帧同步状态已损坏"),
            Self::Preparation(reason) => write!(out, "共同帧参与者准备失败：{reason}"),
        }
    }
}
impl Error for GpuFrameSubmitError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::DeviceLost(info) => Some(info),
            _ => None,
        }
    }
}
