/// 包版本、额度、完整性与作者语义错误；不提供预览fallback成功结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderAssetPackageError {
    UnsupportedVersion(u32),
    LimitExceeded {
        field: &'static str,
        requested: u64,
        max: u64,
    },
    Truncated {
        offset: u64,
        needed: u64,
    },
    InvalidData {
        domain: &'static str,
        key: String,
        reason: String,
    },
    IntegrityMismatch {
        record: Option<u32>,
    },
    AllocationFailed,
}

impl RenderAssetPackageError {
    pub(super) fn invalid(domain: &'static str, key: &str, reason: impl ToString) -> Self {
        Self::InvalidData {
            domain,
            key: key.into(),
            reason: reason.to_string(),
        }
    }
}

impl std::fmt::Display for RenderAssetPackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedVersion(v) => write!(
                f,
                "不支持渲染资产包版本 {v}；只接受当前V{}，请从项目作者源重新构建",
                super::version::RENDER_ASSET_PACKAGE_VERSION
            ),
            Self::LimitExceeded {
                field,
                requested,
                max,
            } => write!(f, "资产包{field}超额：{requested} > {max}"),
            Self::Truncated { offset, needed } => {
                write!(f, "资产包在{offset}处截断，需要{needed}字节")
            }
            Self::InvalidData {
                domain,
                key,
                reason,
            } => write!(f, "资产包{domain} {key}：{reason}"),
            Self::IntegrityMismatch { record } => write!(f, "资产包载荷摘要不匹配：{record:?}"),
            Self::AllocationFailed => f.write_str("资产包CPU分配失败"),
        }
    }
}
impl std::error::Error for RenderAssetPackageError {}

pub(super) fn limit(
    field: &'static str,
    requested: u64,
    max: u64,
) -> Result<(), RenderAssetPackageError> {
    if requested > max {
        Err(RenderAssetPackageError::LimitExceeded {
            field,
            requested,
            max,
        })
    } else {
        Ok(())
    }
}

pub(super) fn add(
    field: &'static str,
    current: &mut u64,
    count: u64,
    max: u64,
) -> Result<(), RenderAssetPackageError> {
    let next = current
        .checked_add(count)
        .ok_or_else(|| RenderAssetPackageError::invalid("容量", field, "累计算术溢出"))?;
    limit(field, next, max)?;
    *current = next;
    Ok(())
}
