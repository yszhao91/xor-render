pub mod math;
pub mod memory_optimization;
pub mod startup_optimization;
pub mod time;

pub use math::{Quat, Vec3};
pub use time::Time;

/// 中文说明：基础模块承载最稳定、最通用的类型和常量。
pub const ENGINE_NAME: &str = "Xor Engine";

/// 中文说明：为工作区入口提供统一横幅，便于后续扩展到版本信息和构建信息。
pub fn workspace_banner(app_name: &str) -> String {
    format!("{ENGINE_NAME} :: {app_name}")
}

/// 中文说明：统一结果类型，避免各模块重复定义返回签名。
pub type XorResult<T> = Result<T, XorError>;

/// 中文说明：统一错误类型，当前先覆盖配置、I/O 和通用消息三类最常见场景。
#[derive(Debug, Clone)]
pub enum XorError {
    Io { context: String, message: String },
    Config { context: String, message: String },
    Message(String),
}

impl XorError {
    pub fn io(context: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Io {
            context: context.into(),
            message: message.into(),
        }
    }

    pub fn config(context: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Config {
            context: context.into(),
            message: message.into(),
        }
    }

    pub fn message(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }
}

impl std::fmt::Display for XorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            XorError::Io { context, message } => write!(f, "[io] {context}: {message}"),
            XorError::Config { context, message } => write!(f, "[config] {context}: {message}"),
            XorError::Message(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for XorError {}
