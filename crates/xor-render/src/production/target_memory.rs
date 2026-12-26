//! 帧附件的逻辑容量合同；分配凭证不等同驱动物理驻留或VRAM峰值。
use serde::{Deserialize, Serialize};

/// 最近成功编码帧的主/辅助附件、源ID Buffer、阴影及Uniform账本；retained含旧owner与闲置池。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrameTargetMemory {
    /// 是否记录过有效生产渲染；旧报告默认值不代表已测零容量。
    pub recorded: bool,
    pub current_capacity_bytes: u64,
    pub live_capacity_bytes: u64,
    pub retained_capacity_bytes: u64,
    /// 自动模式为当前已准入容量水位，固定模式为显式上限。单位 B。
    pub budget_bytes: u64,
    /// 旧回执及显式固定配额均为 false。
    pub automatic_growth: bool,
    /// 当前真正独立的纹理分配数，Bloom关闭时两个采样槽共用一份8B黑纹理。
    pub resource_count: u32,
    pub bloom_fallback_shared: bool,
    /// 当前实际空间AA感知纹理的4WH容量；Disabled为零，不含固定Post Uniform slab。
    pub spatial_aa_capacity_bytes: u64,
    /// 实际场景颜色与深度的采样数；旧报告0表示未记录。
    pub scene_sample_count: u32,
    pub msaa_color_capacity_bytes: u64,
    pub msaa_depth_capacity_bytes: u64,
    /// 真实独立阴影texture allocation数；CSM每族一个array，Disabled一个1×1回退。
    pub shadow_family_count: u32,
    pub shadow_capacity_bytes: u64,
    /// 已准入CSM实际族与每族层数；Single和Disabled均为零。
    pub shadow_csm_family_count: u32,
    pub shadow_csm_cascade_count: u32,
    /// 同target账本实际动态Uniform slab容量，包含设备要求的stride对齐。
    pub shadow_csm_params_capacity_bytes: u64,
    pub shadow_csm_selector_capacity_bytes: u64,
    pub scene_uniform_capacity_bytes: u64,
    pub post_uniform_capacity_bytes: u64,
}
