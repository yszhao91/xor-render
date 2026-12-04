//! 常驻材质纹理的完整mip逻辑容量；与上传padding和驱动VRAM分开。
use serde::{Deserialize, Serialize};

/// 最近成功生产帧的纹理账本快照，旧报告默认值不表示已经测得零容量。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResidentTextureMemory {
    /// 是否来自成功编码帧；旧报告缺字段时为false。
    pub recorded: bool,
    /// 当前缓存实际Texture的全部已分配mip逻辑字节。
    pub current_capacity_bytes: u64,
    /// 当前、旧读者、上传与在途版本仍拥有凭证的总字节。
    pub live_capacity_bytes: u64,
    /// 活版本总量超出当前缓存的部分，不能提前退款。
    pub retained_capacity_bytes: u64,
    /// 此独立材质纹理域的逻辑容量额度。
    pub budget_bytes: u64,
    /// 四个不可变默认纹理；首创268B，跨资产取消恢复复用同分配。
    pub fallback_capacity_bytes: u64,
    /// 当前资产纹理字节，排除固定fallback与暂存padding。
    pub current_asset_capacity_bytes: u64,
    /// 当前独立Texture数包含fallback；同分配的材质槽别名只计一次。
    pub resource_count: u32,
    /// 当前全部实际Texture的mip层数总和，包含四层fallback。
    pub mip_levels: u32,
}
