//! 环境更新事实；desired、已安装候选和真正可见版本分别报告。

/// CPU权威环境源身份，不表示GPU已完成。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EnvironmentSourceDiagnostics {
    pub namespace: String,
    pub key: String,
    pub revision: u64,
    pub content_id: [u8; 32],
}

/// 当前请求相对于可见版本的实际状态。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnvironmentRequestStatus {
    #[default]
    Active,
    Pending,
    Deferred,
    Rejected,
}

/// 合法请求被当前资源owner延期的原因；不能以延期掩盖永久无效输入。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnvironmentDeferReason {
    SourceCopyInFlight,
    ResidentLive,
    ExternalOwners,
}

/// 分帧调度的状态和本帧事件；实际Copy完成由独立回执证明。
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EnvironmentUpdateDiagnostics {
    pub desired: Option<EnvironmentSourceDiagnostics>,
    pub active: Option<EnvironmentSourceDiagnostics>,
    pub candidate: Option<EnvironmentSourceDiagnostics>,
    pub request_status: EnvironmentRequestStatus,
    pub defer_reason: Option<EnvironmentDeferReason>,
    pub device_epoch: u64,
    pub generation: u64,
    pub batch_id: u64,
    pub completed_source_rows: u32,
    pub total_source_rows: u32,
    pub completed_recipes: u32,
    pub total_recipes: u32,
    pub batch_pending: bool,
    pub minimum_required_bytes: u64,
    pub live_capacity_bytes: u64,
    pub budget_bytes: u64,
    /// 本实际编码器中新复制的ENV源字节；包含行padding。
    pub source_new_bytes: u64,
    /// 本实际编码器重放的全部旧ENV源字节，不按desired身份过滤。
    pub source_replayed_bytes: u64,
    pub parameters_new_bytes: u64,
    pub parameters_replayed_bytes: u64,
}

/// 和查询帧号配对的单个实际Cook批次；不含源Copy队列时间。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EnvironmentBatchTiming {
    pub device_epoch: u64,
    pub generation: u64,
    pub batch_id: u64,
    pub recipe_start: u32,
    pub recipe_end: u32,
}
