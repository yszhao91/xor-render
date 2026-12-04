//! 执行能力准入只报告本库实际后端；浏览器主线程不冒充后台工作线程。
use super::JobSystem;
use std::{error::Error, fmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobSystemInitError {
    /// 当前构建没有可启动的原生工作线程；真实Web Worker执行器尚需宿主提供。
    UnsupportedPlatform,
}

impl fmt::Display for JobSystemInitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("当前平台不支持原生工作线程池；浏览器需要真实Web Worker执行器")
    }
}
impl Error for JobSystemInitError {}

impl JobSystem {
    /// 只说明原生线程后端是否存在，不代表某个注入执行器已经启动或完成任务。
    pub const fn native_threads_supported() -> bool {
        !cfg!(target_arch = "wasm32")
    }

    /// 跨平台准入；Web明确拒绝，原生沿原工作池构造，不另起调度算法。
    /// 原生线程创建失败仍沿现有std::thread::spawn行为，不宣称可恢复的OS错误处理。
    pub fn try_new(num_workers: usize) -> Result<Self, JobSystemInitError> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Ok(Self::new(num_workers))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = num_workers;
            Err(JobSystemInitError::UnsupportedPlatform)
        }
    }
}
