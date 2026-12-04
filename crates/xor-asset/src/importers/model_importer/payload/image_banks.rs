//! 借用唯一纹理codec验收新统计；不重写m/Q目录、不先建大型Arc。
use super::*;
pub(super) fn validate(version: u16, bank: &[u8]) -> XorResult<u64> {
    let statistics = bank.starts_with(b"XORTEX13");
    if !bank.starts_with(b"XORTEX12") && !statistics {
        return Err(fail("StaticUv0图片必须有显式12/13来源"));
    }
    if statistics && version < 5 {
        return Err(fail("法线统计需要模型v5，不能伪装为旧v2/v3/v4"));
    }
    crate::TexturePayload::validate_encoded(bank)?;
    if bank.get(9) != Some(&1) {
        return Err(fail("模型图片缺已完成配方来源"));
    }
    if !statistics {
        return Ok(0);
    }
    // 唯一codec已证明13和12同前缀、首层有效且最大；只读容量，不重复解析统计。
    let w = u32::from_le_bytes(bank[17..21].try_into().expect("完整配方首层"));
    let h = u32::from_le_bytes(bank[21..25].try_into().expect("完整配方首层"));
    u64::from(w)
        .checked_mul(h.into())
        .and_then(|n| n.checked_mul(8))
        .map(|n| n.max(16))
        .ok_or_else(source::budget_error)
}
pub(super) fn check_peak(
    total: u64,
    payload: u64,
    copy: u64,
    metric_bytes: u64,
    limits: ModelImportLimits,
) -> XorResult<()> {
    if copy == 0 {
        return Ok(());
    }
    // 统计13的fallible Vec→Arc单面副本与全部typed作者/统计、整包wire共同存活。
    // payload含全部逻辑数据及目录；4KiB是唯一统计codec已有有界目录/scratch保守费。
    let peak = checked_add(
        metric_bytes,
        checked_add(checked_add(total, payload)?, checked_add(copy, 4096)?)?,
    )?;
    if peak > limits.max_working_bytes {
        return Err(source::budget_error());
    }
    Ok(())
}
