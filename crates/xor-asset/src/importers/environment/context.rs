//! 准入针对单次导入与调用者声明的旧源；不代表全进程Arc/RSS限额。
use super::EnvironmentImportError;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EnvironmentRadiancePolicy {
    #[default]
    PreserveEncodedRadiance,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EnvironmentImportSettings {
    pub radiance_policy: EnvironmentRadiancePolicy,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvironmentImportContext {
    pub max_file_bytes: u64,
    pub max_header_bytes: u64,
    pub max_header_line_bytes: u64,
    pub max_dimension: u32,
    pub max_cpu_peak_bytes: u64,
    pub retained_source_bytes: u64,
}
impl Default for EnvironmentImportContext {
    fn default() -> Self {
        Self {
            max_file_bytes: 128 * 1024 * 1024,
            max_header_bytes: 65536,
            max_header_line_bytes: 4096,
            max_dimension: 4096,
            max_cpu_peak_bytes: 1024 * 1024 * 1024,
            retained_source_bytes: 0,
        }
    }
}
impl EnvironmentImportContext {
    /// decoder内部12WH、RGB输出12WH、RGBA32F16WH、half8WH合计48WH。
    /// 额外计文件与32倍头额度，覆盖解析字符串/Exposure数组和小读取缓冲。
    pub fn admitted_peak_bytes(
        &self,
        width: u32,
        height: u32,
        file_bytes: u64,
    ) -> Result<u64, EnvironmentImportError> {
        check("HDR源文件", file_bytes, self.max_file_bytes)?;
        super::validation::dimensions(width, height, self.max_dimension)?;
        let header = self.header_allowance_bytes()?;
        let peak = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|n| n.checked_mul(48))
            .and_then(|n| n.checked_add(header))
            .and_then(|n| n.checked_add(file_bytes))
            .and_then(|n| n.checked_add(self.retained_source_bytes))
            .ok_or(EnvironmentImportError::CapacityOverflow)?;
        check("HDR导入CPU峰值", peak, self.max_cpu_peak_bytes)?;
        Ok(peak)
    }
    pub(super) fn admit_header(&self, file_bytes: u64) -> Result<(), EnvironmentImportError> {
        check("HDR源文件", file_bytes, self.max_file_bytes)?;
        let peak = self
            .header_allowance_bytes()?
            .checked_add(file_bytes)
            .and_then(|n| n.checked_add(self.retained_source_bytes))
            .ok_or(EnvironmentImportError::CapacityOverflow)?;
        check("HDR导入头部CPU额度", peak, self.max_cpu_peak_bytes)
    }
    /// 有限头/元数据保守额；异步调用者必须在读取头之前先获得真实HOST票据。
    pub fn header_allowance_bytes(&self) -> Result<u64, EnvironmentImportError> {
        self.max_header_bytes
            .checked_mul(32)
            .and_then(|n| n.checked_add(self.max_header_line_bytes.checked_mul(2)?))
            .and_then(|n| n.checked_add(4096))
            .ok_or(EnvironmentImportError::CapacityOverflow)
    }
}
pub(super) fn check(
    resource: &'static str,
    required: u64,
    max: u64,
) -> Result<(), EnvironmentImportError> {
    if required > max {
        Err(EnvironmentImportError::Limit {
            resource,
            required,
            max,
        })
    } else {
        Ok(())
    }
}
