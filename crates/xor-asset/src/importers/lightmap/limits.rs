//! 借用输入、旧源、完整wire及typed副本联合准入；不提高原1GiB任务额度。
use super::error;
use xor_base::XorResult;

/// 外部lightmap独立有界合同；所有调用都必须计调用者仍持有的源。
#[derive(Debug, Clone, Copy)]
pub struct LightmapPayloadLimits {
    pub max_dimension: u32,
    pub max_manifest_bytes: u64,
    pub max_receivers: u32,
    pub max_cpu_peak_bytes: u64,
    pub retained_source_bytes: u64,
}
impl Default for LightmapPayloadLimits {
    fn default() -> Self {
        Self {
            max_dimension: 4096,
            max_manifest_bytes: 65536,
            max_receivers: 4096,
            max_cpu_peak_bytes: 1 << 30,
            retained_source_bytes: 0,
        }
    }
}
impl LightmapPayloadLimits {
    /// 任意二维图，不继承环境2:1限制；返回真实32F字节。
    pub fn pixel_bytes(self, width: u32, height: u32) -> XorResult<u64> {
        let max = self.max_dimension.min(4096);
        if width == 0 || height == 0 || width > max || height > max {
            return Err(error("lightmap必须是正二维尺寸且不超过4096"));
        }
        u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|n| n.checked_mul(16))
            .ok_or_else(|| error("lightmap像素容量溢出"))
    }
    pub(super) fn small_bytes(self, bytes: u64) -> XorResult<()> {
        if bytes > self.max_manifest_bytes.min(65536) {
            Err(error("lightmap manifest/元数据超过原64KiB限制"))
        } else {
            Ok(())
        }
    }
    pub(super) fn admit(self, wire: u64, pixels: u64, small: u64, copies: u64) -> XorResult<()> {
        let peak = pixels
            .checked_mul(copies)
            .and_then(|n| n.checked_add(wire))
            .and_then(|n| n.checked_add(small.checked_mul(32)?))
            .and_then(|n| n.checked_add(self.retained_source_bytes))
            .ok_or_else(|| error("lightmap联合CPU容量溢出"))?;
        if peak > self.max_cpu_peak_bytes.min(1 << 30) {
            Err(error(format!("lightmap联合CPU容量{peak}超过原任务额度")))
        } else {
            Ok(())
        }
    }
}
