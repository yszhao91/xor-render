//! 当前帧M1事实：相机Reverse-Z近1/远0，HZB为保守min下界；局部费用不是VRAM。
//! 背景/无效/子正规深度向0，NPOT奇数轴覆盖重叠3child；M2仅显式开启当前帧保守查询。
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OcclusionProducerDiagnostics {
    pub recorded: bool,
    pub enabled: bool,
    /// 本帧实际Count/HISM/Flat至少一个view读取HZB；不是开关或producer成功的推测。
    pub query_enabled: bool,
    #[serde(default)]
    pub query_view_count: u32,
    pub unsupported_reason: Option<String>,
    pub view_count: u32,
    pub seed_candidates: u32,
    pub seed_bins: u32,
    /// 有界候选index上界，不是GPU实际提交三角数。
    pub seed_index_work_bound: u64,
    pub catalog_revision: u64,
    pub current_capacity_bytes: u64,
    pub live_capacity_bytes: u64,
    pub retained_capacity_bytes: u64,
    pub budget_bytes: u64,
}
