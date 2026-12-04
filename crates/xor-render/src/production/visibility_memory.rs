//! Visibility Buffer的逻辑descriptor容量；不等同驱动物理分配或VRAM驻留。
use serde::{Deserialize, Serialize};

/// 固定视图params、六目录Buffer、可选Hierarchy与Count，不含输入对象表与LOD。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisibilityBufferMemory {
    /// 成功生产帧实际记录；旧JSON缺字段默认false，不等于测得零容量。
    pub recorded: bool,
    pub current_capacity_bytes: u64,
    /// 当前、旧Copy/Compute/Raster读者及尚未消费计划的全部逻辑费用。
    pub live_capacity_bytes: u64,
    pub retained_capacity_bytes: u64,
    pub budget_bytes: u64,
    pub params_capacity_bytes: u64,
    pub scratch_capacity_bytes: u64,
    pub scan_stages_capacity_bytes: u64,
    pub catalog_capacity_bytes: u64,
    pub visible_capacity_bytes: u64,
    pub indirect_capacity_bytes: u64,
    /// bases GPU句柄只由draw BindGroup持有，计费记录其创建时完整descriptor。
    pub bases_capacity_bytes: u64,
    pub hierarchy_capacity_bytes: u64,
    /// 独立caster七缓冲的当前实际描述容量；已包含在current总量，不能再相加。
    pub shadow_caster_capacity_bytes: u64,
    pub shadow_caster_family_count: u32,
    /// 当前Count七Buffer子项，已计入current；旧Count仅保留在父域live/retained。
    pub draw_count: super::DrawCountBufferMemory,
}
