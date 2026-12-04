//! 有界导入的结构化拒绝；不会在失败时发布部分环境载荷。
use std::{error::Error, fmt};
#[derive(Debug, Clone, PartialEq)]
pub enum EnvironmentImportError {
    Io(String),
    Decode(String),
    InvalidHeader(&'static str),
    InvalidPayload(&'static str),
    Unsupported(&'static str),
    Limit {
        resource: &'static str,
        required: u64,
        max: u64,
    },
    CapacityOverflow,
    InvalidSample {
        pixel: usize,
        component: usize,
    },
}
impl EnvironmentImportError {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Io(_) => "环境源读取失败",
            Self::Decode(_) => "HDR像素解码失败",
            Self::InvalidHeader(reason)
            | Self::InvalidPayload(reason)
            | Self::Unsupported(reason) => reason,
            Self::Limit { .. } => "环境导入超出任务上限",
            Self::CapacityOverflow => "环境CPU字节算术溢出",
            Self::InvalidSample { .. } => "环境像素必须为有限非负且不大于65504的RGB，alpha必须为1",
        }
    }
}
impl fmt::Display for EnvironmentImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(detail) | Self::Decode(detail) => write!(f, "{}：{detail}", self.reason()),
            Self::Limit {
                resource,
                required,
                max,
            } => write!(f, "{resource}需要{required}字节/单位，任务上限{max}"),
            Self::InvalidSample { pixel, component } => {
                write!(f, "{}：像素{pixel}分量{component}", self.reason())
            }
            _ => f.write_str(self.reason()),
        }
    }
}
impl Error for EnvironmentImportError {}
impl From<std::io::Error> for EnvironmentImportError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}
