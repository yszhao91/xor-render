//! 原所有者的configuration职责；复用同一模型和执行合同。
use super::*;

/// 目标平台
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPlatform {
    Windows,
    Linux,
    MacOS,
    Android,
    IOS,
    Web,
}

/// 压缩级别
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionLevel {
    None,
    Fast,
    Balanced,
    Best,
}

/// Cook配置
#[derive(Debug, Clone)]
pub struct CookConfig {
    pub source_dir: PathBuf,
    pub output_dir: PathBuf,
    pub platform: TargetPlatform,
    pub compression: CompressionLevel,
    pub parallel: bool,
    pub max_workers: usize,
}

impl Default for CookConfig {
    fn default() -> Self {
        Self {
            source_dir: PathBuf::from("assets"),
            output_dir: PathBuf::from("cooked"),
            platform: TargetPlatform::Windows,
            compression: CompressionLevel::Balanced,
            parallel: true,
            max_workers: 4, // 默认4个工作线程
        }
    }
}
