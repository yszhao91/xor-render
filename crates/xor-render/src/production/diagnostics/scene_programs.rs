//! 固定惰性程序族的创建事实；原字段不含基础 Scene/Post/环境卷积及驱动内部缓存；required前缀单列基础Visible/Direct族。

/// 最近成功编码帧的惰性程序准备记录；历史报告没有该字段时 recorded=false。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SceneProgramDiagnostics {
    pub recorded: bool,
    /// 当前 renderer 保留的内置程序与按需表面实际 PSO 数；不是模块数或GPU字节。
    pub prepared_pipelines: u32,
    pub pipeline_limit: u32,
    /// bit0透明、bit1LOD、bit2HZB、bit3阴影caster、bit4draw-count、bit5共享表面。
    pub prepared_family_mask: u8,
    /// 本次成功候选创建的 PSO 数；稳定复用帧严格为零。
    pub frame_created_pipelines: u32,
    /// 同步创建和错误Scope结束的CPU墙钟；包含等待，不是GPU执行时间。
    pub frame_preparation_cpu_ns: u64,
    /// 包括后续身份拒绝和编译失败的真实冷准备尝试，不等同成功发布次数。
    pub creation_attempts: u64,
    pub total_preparation_cpu_ns: u64,
    pub budget_rejections: u64,
    pub compilation_failures: u64,
    /// 基础Visible类别仅计真实PSO，不占上方optional limit，也不是GPU字节。
    #[serde(default)]
    pub required_visible_prepared_pipelines: u32,
    #[serde(default)]
    pub required_visible_pipeline_limit: u32,
    #[serde(default)]
    pub required_visible_frame_created_pipelines: u32,
    /// 仅该族原factory的CPU wall；不含共享Scope等待，不与联合wall相加。
    #[serde(default)]
    pub required_visible_frame_factory_cpu_ns: u64,
    #[serde(default)]
    pub required_visible_creation_attempts: u64,
    #[serde(default)]
    pub required_visible_total_factory_cpu_ns: u64,
    #[serde(default)]
    pub required_visible_compilation_failures: u64,
    /// Direct类别只计本Renderer真实基础槽；历史缺字段是未报告，不是零创建证明。
    #[serde(default)]
    pub required_direct_recorded: bool,
    #[serde(default)]
    pub required_direct_prepared_mask: u8,
    #[serde(default)]
    pub required_direct_prepared_pipelines: u32,
    #[serde(default)]
    pub required_direct_pipeline_limit: u32,
    #[serde(default)]
    pub required_direct_frame_created_mask: u8,
    #[serde(default)]
    pub required_direct_frame_created_pipelines: u32,
    /// 原factory CPU墙钟，不含Scope等待，不是驱动编译/GPU时间。
    #[serde(default)]
    pub required_direct_frame_factory_cpu_ns: u64,
    #[serde(default)]
    pub required_direct_creation_attempts: u64,
    #[serde(default)]
    pub required_direct_total_factory_cpu_ns: u64,
    #[serde(default)]
    pub required_direct_compilation_failures: u64,
}
