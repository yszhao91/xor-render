//! 实际worker的wall计时；包含I/O等待，不称线程CPU周期或GPU时间。

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvironmentPreparationTimings {
    pub worker_thread_id: String,
    /// 只有实际execute才增加；提交Busy不算一次probe尝试。
    pub attempt: u32,
    pub queue_us: f64,
    pub probe_us: f64,
    /// whole file读取及严格HDR解码、float验证共同计入。
    pub decode_us: f64,
    /// 原生产hash/half/统计/资产装配，不替换算法或减少样本。
    pub ctor_us: f64,
    /// execute内准备及临时预留清理的wall跨度；不包括之后发布消息和Job字段析构。
    pub worker_total_us: f64,
    pub request_to_ready_us: f64,
    pub poll_delay_us: f64,
    /// worker完成准备/临时清理时观察的取消延迟；terminal由pump另外真实确认。
    pub cancel_to_exit_us: Option<f64>,
}
