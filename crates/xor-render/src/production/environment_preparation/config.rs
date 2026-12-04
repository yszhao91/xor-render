//! 一个宿主服务共享现有任务池；队列/控制记录的上限固定，避免多窗口放大并发。

/// 请求和旧外部handle共同占用的控制存储硬上限。
pub const ENVIRONMENT_PREPARATION_CONTROL_BYTES: u64 = 64 * 1024;
/// 活控制owner和受管源owner各自不得超过这个数量。
pub const ENVIRONMENT_PREPARATION_MAX_OWNERS: u32 = 64;
pub(super) const MAX_STRING_BYTES: usize = 4096;
// 服务、槽、有限registry索引和一个worker的固定控制对象预先占原64KiB的一部分。
pub(super) const CONTROL_BASELINE_BYTES: u64 = 4096;

/// CPU受控载荷额度与GPU resident/staging额度独立，不代表进程RSS。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvironmentPreparationConfig {
    pub host_budget_bytes: u64,
}

impl Default for EnvironmentPreparationConfig {
    fn default() -> Self {
        Self {
            host_budget_bytes: 1024 * 1024 * 1024,
        }
    }
}
