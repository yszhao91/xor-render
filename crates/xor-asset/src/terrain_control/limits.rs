//! 容量沿调用方联合账本准入；不借默认值覆盖更紧的上游限制。
use xor_base::{XorError, XorResult};
#[derive(Debug, Clone, Copy)]
pub struct TerrainControlLimits {
    pub max_payload_bytes: u64,
    pub max_cpu_peak_bytes: u64,
    pub retained_source_bytes: u64,
    /// 首批规范源上限2049；调用者只能在该上限内进一步缩限。
    pub max_dimension: u32,
    pub max_sample_visits: u64,
}
impl Default for TerrainControlLimits {
    fn default() -> Self {
        Self {
            max_payload_bytes: 32 << 20,
            max_cpu_peak_bytes: 256 << 20,
            retained_source_bytes: 0,
            max_dimension: 2049,
            max_sample_visits: 8_388_608,
        }
    }
}
impl TerrainControlLimits {
    pub(super) fn checked(
        self,
        width: u32,
        height: u32,
        copies: u64,
        extra: u64,
    ) -> XorResult<usize> {
        if width < 2
            || height < 2
            || width > self.max_dimension.min(2049)
            || height > self.max_dimension.min(2049)
        {
            return Err(invalid("控制源矩形尺寸必须在2..实际max_dimension内"));
        }
        let raw = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| invalid("控制源容量溢出"))?;
        let peak = raw
            .checked_mul(copies)
            .and_then(|n| n.checked_add(extra))
            .and_then(|n| n.checked_add(self.retained_source_bytes))
            .ok_or_else(|| invalid("控制源联合峰值溢出"))?;
        if raw > self.max_payload_bytes || peak > self.max_cpu_peak_bytes {
            return Err(invalid("控制源载荷或联合工作容量超过额度"));
        }
        usize::try_from(raw).map_err(|_| invalid("控制源超过主机地址范围"))
    }
}
pub(super) fn invalid(reason: &str) -> XorError {
    XorError::message(format!("地表控制源: {reason}"))
}
