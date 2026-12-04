//! 同源、冷工作阵列和最终Vec→Arc真实逻辑峰值；分配前拒绝，不提高原额度。
use super::{
    super::{payload::invalid, HeightfieldLimits, HeightfieldPayload},
    HeightfieldErosionRecipe,
};
use xor_base::XorResult;
/// retained_source_bytes在本kernel中排除借入的这个source一次；本计划显式计入source。
/// 宿主若原银行已经计入它，必须按实际Arc身份去重后减去其logical_bytes，不能凭key猜。
#[derive(Debug, Clone, Copy)]
pub struct HeightfieldErosionLimits {
    pub heightfield: HeightfieldLimits,
    pub max_work_cell_visits: u64,
}
impl Default for HeightfieldErosionLimits {
    fn default() -> Self {
        Self {
            heightfield: Default::default(),
            max_work_cell_visits: 1 << 28,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeightfieldErosionPlan {
    pub sample_count: u64,
    pub work_cell_visits: u64,
    pub owned_peak_bytes: u64,
    pub joint_peak_bytes: u64,
}
impl HeightfieldErosionPlan {
    /// 各阶段不叠加已释放阵列：热阶段20N、水力76N、Vec→Arc打包20N。
    pub fn new(
        source: &HeightfieldPayload,
        recipe: &HeightfieldErosionRecipe,
        limits: HeightfieldErosionLimits,
    ) -> XorResult<Self> {
        recipe.validate()?;
        let source_bytes = limits
            .heightfield
            .checked_bytes(source.width(), source.height(), 1)?;
        let count = source_bytes / 4;
        let t = recipe
            .thermal
            .as_ref()
            .map_or(0, |t| u64::from(t.iterations));
        let h = recipe
            .hydraulic
            .as_ref()
            .map_or(0, |h| u64::from(h.iterations));
        let visits = count
            .checked_mul(3 * t + 8 * h + 16)
            .ok_or_else(|| invalid("侵蚀工作量溢出"))?;
        // 4KiB覆盖有界控制/统计结构；不包含allocator/RSS，不能称实际内存测量。
        let owned = count
            .checked_mul(if h > 0 { 76 } else { 20 })
            .and_then(|n| n.checked_add(4096))
            .ok_or_else(|| invalid("侵蚀工作峰值溢出"))?;
        let joint = owned
            .checked_add(limits.heightfield.retained_source_bytes)
            .ok_or_else(|| invalid("侵蚀联合峰值溢出"))?;
        if visits > limits.max_work_cell_visits
            || owned > 256 << 20
            || joint > limits.heightfield.max_cpu_peak_bytes
        {
            return Err(invalid("侵蚀有界工作量或局部256MiB/联合高度额度不足"));
        }
        Ok(Self {
            sample_count: count,
            work_cell_visits: visits,
            owned_peak_bytes: owned,
            joint_peak_bytes: joint,
        })
    }
}
