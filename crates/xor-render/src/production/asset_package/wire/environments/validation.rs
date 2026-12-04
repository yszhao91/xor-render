//! 借用codec已完整验证后核对目录身份；不创建大型typed源或HALF。
use super::*;
use std::collections::HashSet;
pub(in crate::production::asset_package) fn validate_all(
    sources: &[WireEnvironment],
    records: &[BlobRecord],
) -> Result<(), Error> {
    let mut keys = HashSet::new();
    keys.try_reserve(sources.len())
        .map_err(|_| Error::AllocationFailed)?;
    for source in sources {
        if source.namespace.trim().is_empty()
            || source.key.trim().is_empty()
            || !keys.insert((source.namespace.as_str(), source.key.as_str()))
        {
            return Err(Error::invalid(
                "环境",
                &source.key,
                "空namespace/key或重复身份",
            ));
        }
        let record = records
            .get(source.bank as usize)
            .filter(|r| r.kind == BlobKind::Environment)
            .ok_or_else(|| Error::invalid("环境", &source.key, "源bank不存在或类型错误"))?;
        if record.environment_content != Some(source.content_id) {
            return Err(Error::invalid(
                "环境",
                &source.key,
                "规范32F内容身份与目录不匹配",
            ));
        }
    }
    Ok(())
}
