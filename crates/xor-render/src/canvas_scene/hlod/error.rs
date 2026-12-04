//! 冷目录/来源错误统一报告；验证失败不能发布部分森林。

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasHlodError {
    InvalidGroup {
        group_id: String,
        reason: &'static str,
    },
    CapacityExceeded {
        resource: &'static str,
        required: u64,
        limit: u64,
    },
    AllocationFailed(&'static str),
    InvalidSource {
        object_id: String,
        reason: &'static str,
    },
}

impl std::fmt::Display for CanvasHlodError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidGroup { group_id, reason } => {
                write!(formatter, "HLOD组 {group_id} 无效：{reason}")
            }
            Self::CapacityExceeded {
                resource,
                required,
                limit,
            } => {
                write!(
                    formatter,
                    "HLOD{resource}容量超限：需要{required}，上限{limit}"
                )
            }
            Self::AllocationFailed(resource) => write!(formatter, "HLOD{resource}分配失败"),
            Self::InvalidSource { object_id, reason } => {
                write!(formatter, "HLOD来源 {object_id} 无效：{reason}")
            }
        }
    }
}
impl std::error::Error for CanvasHlodError {}

pub(super) fn invalid(group: &str, reason: &'static str) -> CanvasHlodError {
    CanvasHlodError::InvalidGroup {
        group_id: group.into(),
        reason,
    }
}
