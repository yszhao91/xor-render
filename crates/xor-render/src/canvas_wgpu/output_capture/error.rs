/// 输出前置准入、提交、读回或文件发布失败；已有输出不会被覆盖。
#[derive(Debug)]
pub enum CanvasCaptureError {
    Invalid(&'static str),
    Capacity {
        required_bytes: u64,
        limit_bytes: u64,
    },
    ArithmeticOverflow,
    Allocation,
    Graph(crate::production::ProductionGraphError),
    ContextMismatch,
    NotSubmitted,
    Readback(String),
    Io(std::io::Error),
}
impl std::fmt::Display for CanvasCaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "输出请求无效：{reason}"),
            Self::Capacity {
                required_bytes,
                limit_bytes,
            } => write!(f, "输出容量 {required_bytes} 超过原额度 {limit_bytes}"),
            Self::ArithmeticOverflow => f.write_str("输出容量计算溢出"),
            Self::Allocation => f.write_str("输出CPU工作区分配失败"),
            Self::Graph(reason) => write!(f, "输出帧图无法配对同帧附件：{reason}"),
            Self::ContextMismatch => f.write_str("输出与共同帧来自不同GPU Context"),
            Self::NotSubmitted => f.write_str("捕获未由原共同帧成功提交"),
            Self::Readback(reason) => write!(f, "输出读回失败：{reason}"),
            Self::Io(error) => write!(f, "输出文件失败：{error}"),
        }
    }
}
impl std::error::Error for CanvasCaptureError {}
impl From<std::io::Error> for CanvasCaptureError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
