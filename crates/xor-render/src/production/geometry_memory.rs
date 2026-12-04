//! 共享几何Buffer的逻辑描述容量；不等同驱动物理分配或VRAM驻留。
use serde::{Deserialize, Serialize};

/// 覆盖当前几何页的顶点/索引（含特征边与LOD）；其他Scene域另计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeometryBufferMemory {
    /// 最近成功编码的实际生产帧有记录；旧报告默认false不表示已测零容量。
    pub recorded: bool,
    pub current_capacity_bytes: u64,
    /// 当前、旧Copy/光栅读者和未消费计划的全部逻辑费用。
    pub live_capacity_bytes: u64,
    pub retained_capacity_bytes: u64,
    pub budget_bytes: u64,
    pub vertex_capacity_bytes: u64,
    pub index_capacity_bytes: u64,
    /// 当前实际页数量，初始4B/4B空种子也如实计一页。
    pub page_count: u32,
    /// 页内实际载荷，包含为边界复制的顶点；不同于CPU原始全局几何。
    pub vertex_used_bytes: u64,
    pub index_used_bytes: u64,
}
