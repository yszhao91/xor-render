//! 局部阴影实际调度诊断；未选灯仍按原灯表照明，不声称已拥有阴影。
/// 有界容量选择与实际费用；不表示质量、耗时或GPU完成。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LocalShadowDiagnostics {
    /// 当前实际Render可消费；NoRender保留收费目录但此值为false。
    #[serde(default)]
    pub active: bool,
    pub requested_families: u32,
    pub selected_families: u32,
    pub unselected_families: u32,
    pub selected_faces: u32,
    pub actual_resolution: u32,
    pub current_target_bytes: u64,
    pub current_caster_bytes: u64,
}
