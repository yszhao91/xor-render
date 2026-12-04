//! 场景局部实例更新合同；修订校验与原子验证防止覆盖新快照。

use serde::{Deserialize, Serialize};

/// 描述可变实例及内联表面数值；几何、纹理或资产槽变化仍通过权威快照提交。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasInstanceUpdate {
    pub object_id: String,
    /// None不改层，Some(0)显式隐藏；不改变几何或材质批次。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<super::CanvasLayerMask>,
    /// None保留光照层，Some(0)取消直接灯资格，不改变可见性或几何。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lighting_layers: Option<super::CanvasLayerMask>,
    /// 已有几何行仅更新整数元数据；新增或移除隐藏投影几何需完整装配。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow_caster_policy: Option<super::CanvasShadowCasterPolicy>,
    pub position: Option<[f32; 3]>,
    pub rotation_degrees: Option<[f32; 3]>,
    pub scale: Option<[f32; 3]>,
    pub selected: Option<bool>,
    /// 实例交互标志；变更不拆分共享材质或改变Alpha阈值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hovered: Option<bool>,
    /// 内联表面当前值；命名/网格默认材质仍按资产解析优先。双面状态变化走结构装配。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_surface: Option<crate::production::RenderMaterialSurface>,
}

/// base_revision 必须等于渲染器当前修订，revision 必须等于 base_revision + 1。
/// 多次业务变更可先合并进同一包，但不能跳过未应用的包修订。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasInstanceDelta {
    pub base_revision: u64,
    pub revision: u64,
    pub updates: Vec<CanvasInstanceUpdate>,
}

/// 一次批次全部验证后才提交；任何错误都不修改快照或待上传集合。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasDeltaError {
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    NonSequentialRevision,
    InvalidEnvironment {
        reason: &'static str,
    },
    InvalidObject {
        object_id: String,
        reason: &'static str,
    },
}

impl std::fmt::Display for CanvasDeltaError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RevisionConflict { expected, actual } => write!(
                formatter,
                "实例 Delta 修订冲突：期望 {expected}，当前 {actual}"
            ),
            Self::NonSequentialRevision => formatter
                .write_str("实例 Delta 的新修订必须等于基础修订加一；出现缺口时需重新同步快照"),
            Self::InvalidEnvironment { reason } => write!(formatter, "环境增量无效：{reason}"),
            Self::InvalidObject { object_id, reason } => {
                write!(formatter, "实例 Delta 对象 {object_id} 无效：{reason}")
            }
        }
    }
}
impl std::error::Error for CanvasDeltaError {}
