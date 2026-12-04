//! 多灯生产执行事实；候选策略与成本、成熟度验收分别报告。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LocalLightingDiagnostics {
    /// 启用、正强度且通过数值验证的局部灯行数，不含方向光。
    pub source_local_lights: u32,
    /// Uniform兼容缓存的行数；Forward+照明读取完整灯表，不能将两者相加。
    pub uniform_local_lights: u32,
    /// 本帧已装配Forward+候选视图，不代表三维分簇或成熟度验收。
    pub forward_plus: bool,
    /// 本帧真实装配深度候选与XY相交，不代表三维空间分簇的全部能力。
    pub depth_clustering: bool,
    /// 实际启用的深度层数；关闭或没有多灯视图时为零。
    pub depth_slices: u32,
    /// 实际CPU灯行上传字节；稳定数值为零，不含逐视图160B参数。
    pub uploaded_light_bytes: u64,
    /// 当前灯表实际保留容量，包含幂次扩容余量，不是全在途版本总量。
    pub light_table_capacity_bytes: u64,
    /// 当前逐视图目录的实际保留容量，缩小视图后可能大于有效数据。
    pub tile_mask_capacity_bytes: u64,
    /// 本帧实际编码的候选生成Compute次数，不能作为性能收益。
    pub compute_dispatches: u32,
    /// 本帧实际创建的多灯主图绑定组数量；稳定绑定为零。
    pub bind_groups_created: u32,
    /// 所有视图灯数乘(XY tile数＋启用Z层数)，作为64M整帧上界，非实际GPU写入数。
    pub worst_case_tile_writes: u64,
    /// 局部灯表/目录/参数全部存活版本的逻辑容量；含命令和重放读者，不是 VRAM。
    pub tracked_live_capacity_bytes: u64,
    /// 当前灯表及视图mask/参数的逻辑容量；复用同一分配不重复收费。
    pub tracked_current_capacity_bytes: u64,
    /// live-current；可能包含已完成但日志/后继读者仍保留的旧版本，非精确在途量。
    pub tracked_retained_capacity_bytes: u64,
    /// 上述局部域的逻辑预算，尚未涵盖全场景/附件/纹理和驱动开销。
    pub tracked_budget_bytes: u64,
    /// 本帧实际联合稀疏目录视图；不代表候选更少或GPU时间下降。
    pub directory_views: u32,
    /// 原lighting账本内实际scan临时Buffer容量。
    pub directory_scratch_bytes: u64,
    /// 不可变动态布局Uniform真实容量，包括Device对齐余量。
    pub directory_uniform_bytes: u64,
}
