//! GPU Mesh LOD实际Buffer逻辑容量；不代表驱动物理显存或驻留测量。
use serde::{Deserialize, Serialize};

/// 单独预算域覆盖11个基础分配、地形目录、可选Count及所有旧owner/命令/未消费计划。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeshLodBufferMemory {
    pub recorded: bool,
    pub current_capacity_bytes: u64,
    pub live_capacity_bytes: u64,
    pub retained_capacity_bytes: u64,
    pub budget_bytes: u64,
    pub sources_capacity_bytes: u64,
    pub errors_capacity_bytes: u64,
    pub catalog_capacity_bytes: u64,
    pub selected_capacity_bytes: u64,
    pub visible_capacity_bytes: u64,
    pub indirect_capacity_bytes: u64,
    pub bases_capacity_bytes: u64,
    pub params_capacity_bytes: u64,
    pub selectors_capacity_bytes: u64,
    pub scratch_capacity_bytes: u64,
    pub history_capacity_bytes: u64,
    /// 当前地形 patch 目录和双 scratch 三个实际 Buffer，已计入 current。
    pub terrain_capacity_bytes: u64,
    /// 当前Count七Buffer子项，已计入current；原始Args仍只在indirect子项收费。
    pub draw_count: super::DrawCountBufferMemory,
}
