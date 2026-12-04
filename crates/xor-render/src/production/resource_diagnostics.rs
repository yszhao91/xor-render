//! 主动查询的纯CPU观察值；不持GPU/预算票据，不把逻辑容量当物理VRAM。
use serde::{Deserialize, Serialize};

/// 固定原账本域；Count/caster不另列可相加的账本，Temporal属于原场景表/附件域。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceBudgetDomain {
    Geometry,
    SceneTables,
    Visibility,
    MeshLod,
    FrameTargets,
    MaterialTextures,
    LocalLighting,
    Occlusion,
    Environment,
}
impl ResourceBudgetDomain {
    /// 稳定标识同时供JSON和原生表格使用；不同域的局部分配编号不能合并。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Geometry => "geometry",
            Self::SceneTables => "scene_tables",
            Self::Visibility => "visibility",
            Self::MeshLod => "mesh_lod",
            Self::FrameTargets => "frame_targets",
            Self::MaterialTextures => "material_textures",
            Self::LocalLighting => "local_lighting",
            Self::Occlusion => "occlusion",
            Self::Environment => "environment",
        }
    }
}
/// 最近成功编码的current字段覆盖范围；不是本次查询时全current owner分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncodedCapacityScope {
    DomainCurrent,
    /// NoRender也会刷新原域统计，当前无法证明与最近成功编码帧同版。
    UnassociatedDomainStats,
    /// 不含独立刚体previous/input；其费用仍完整包含在scene_tables live。
    SceneTablesAndMaterialBindings,
    /// 不含独立motion late Uniform/TAA历史；它们仍完整包含在frame_targets live。
    /// pose源及previous-input属于scene_tables，不是本账本的子项。
    MainAuxiliaryShadowAndFrameUniforms,
}
/// 独立读取一个原子账本；预留也收费，跨行读取不是同一原子事务。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceBudgetSnapshot {
    pub domain: ResourceBudgetDomain,
    pub live_charged_bytes: u64,
    pub limit_bytes: u64,
    pub last_encoded_current_bytes: Option<u64>,
    pub last_encoded_scope: EncodedCapacityScope,
}
impl ResourceBudgetSnapshot {
    /// 保留零额度与不可失败旧入口种子欠额，不提高用户配置。
    pub const fn over_limit_bytes(self) -> u64 {
        self.live_charged_bytes.saturating_sub(self.limit_bytes)
    }
    /// 零额度没有可定义的比例，不能把0/0显示成空闲100%。
    pub fn quota_fraction(self) -> Option<f64> {
        (self.limit_bytes != 0).then(|| self.live_charged_bytes as f64 / self.limit_bytes as f64)
    }
}
/// 只读上传目录最多检查64条/类；不会poll、drain、触发退役或回收。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadResourceSnapshot {
    pub live_charged_bytes: u64,
    pub limit_bytes: u64,
    pub pending_frames: u64,
    pub observed_pending_frames: u32,
    /// 原状态0不能区分encode未提交和已提交在途，禁止改名in_flight。
    pub encoded_or_submitted_unfinished: u32,
    pub completed_awaiting_retirement: u32,
    pub canceled_awaiting_retirement: u32,
    pub unknown_states: u32,
    /// 已进入原free目录的容量下界；不表示整个GPU已经完成。
    pub idle_buffer_bytes_lower_bound: u64,
    pub idle_sample_complete: bool,
}
/// 实际已编译图的有界Pass目录；不冒充全部资源/物理alias的可视化。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceGraphSnapshot {
    /// 原图缓存没有发布执行帧身份；None明确未知，不能借用last_encoded_frame_index。
    pub associated_encoded_frame_index: Option<u64>,
    pub compiled_passes: Vec<super::ProductionPass>,
    pub total_compiled_passes: u64,
    pub truncated: bool,
}
/// 查询时间各域独立读取；没有跨账本总数、VRAM或GPU完成推断。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RendererResourceSnapshot {
    pub last_encoded_frame_index: Option<u64>,
    pub budgets: [ResourceBudgetSnapshot; 9],
    pub uploads: UploadResourceSnapshot,
    /// 原target账本内子集，不能与live再相加。
    pub attachment_pool: super::FrameAttachmentPoolDiagnostics,
    pub graph: ResourceGraphSnapshot,
}
#[cfg(test)]
#[path = "resource_diagnostics/tests.rs"]
mod tests;
