//! 全部长度和阶段峰值在大型分配之前准入；是本次操作逻辑容量，不是全进程RSS。
use super::super::{context::check, validation, EnvironmentImportError as Error};

/// 编码源与输出、解码源与Vec→Arc暂时双份像素均真实计入冷操作峰值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvironmentPayloadLimits {
    pub max_encoded_bytes: u64,
    pub max_metadata_bytes: u64,
    pub max_dimension: u32,
    pub max_cpu_peak_bytes: u64,
    /// 调用者保留的其他源/旧所有者；同一输入由codec自己计，不重复加入。
    pub retained_source_bytes: u64,
}
impl Default for EnvironmentPayloadLimits {
    fn default() -> Self {
        Self {
            max_encoded_bytes: 256 * 1024 * 1024,
            max_metadata_bytes: 65_536,
            max_dimension: 4096,
            max_cpu_peak_bytes: 1024 * 1024 * 1024,
            retained_source_bytes: 0,
        }
    }
}
impl EnvironmentPayloadLimits {
    pub(super) fn decoded_bytes(self, width: u32, height: u32) -> Result<u64, Error> {
        validation::dimensions(width, height, self.max_dimension)?;
        u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|n| n.checked_mul(16))
            .ok_or(Error::CapacityOverflow)
    }
    pub(super) fn metadata(self, bytes: u64) -> Result<(), Error> {
        check("环境载荷元数据", bytes, self.max_metadata_bytes.min(65_536))
    }
    pub(super) fn encoded(self, bytes: u64) -> Result<(), Error> {
        check("环境载荷编码", bytes, self.max_encoded_bytes)
    }
    /// 小目录按8倍wire元数据保守计入String/Vec/解析临时空间。
    /// decode=true还包含Vec→Arc期间第二份像素；输入bytes即使借用也不算免费。
    pub(super) fn admit(
        self,
        encoded: u64,
        decoded: u64,
        metadata: u64,
        decode: bool,
    ) -> Result<(), Error> {
        self.encoded(encoded)?;
        self.metadata(metadata)?;
        let peak = encoded
            .checked_add(
                decoded
                    .checked_mul(if decode { 2 } else { 1 })
                    .ok_or(Error::CapacityOverflow)?,
            )
            .and_then(|n| n.checked_add(metadata.checked_mul(8)?))
            .and_then(|n| n.checked_add(self.retained_source_bytes))
            .ok_or(Error::CapacityOverflow)?;
        check("环境载荷CPU峰值", peak, self.max_cpu_peak_bytes)
    }
    pub(super) fn admit_probe(self, encoded: u64, metadata: u64) -> Result<(), Error> {
        self.admit(encoded, 0, metadata, false)
    }
}
