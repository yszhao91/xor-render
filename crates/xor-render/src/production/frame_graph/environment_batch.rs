//! 有界更新的后端无关访问值；源Copy先在上传域编码，图不伪造空Cook。
use crate::AccessMode;

/// candidate资源角色；active Fragment输入由版本单独声明。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnvironmentGraphRole {
    Panorama,
    SourceCube,
    ProjectionRadiance,
    ProjectionDirections,
    Diffuse,
    Prefilter,
    Dfg,
    RecipeParameters,
}

/// 读访问的实际初始化来源；不能由资源名字推断已完成。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentInitializationProof {
    CompletedPrefix,
    EarlierInBatch,
    MappedAtCreation,
}

/// 对应原recipe的具体面/mip/矩形；Buffer的origin.x/extent.x为字节。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentGraphAccess {
    pub role: EnvironmentGraphRole,
    pub recipe_index: Option<usize>,
    pub mip: u32,
    pub face: Option<u32>,
    pub origin: [u32; 2],
    pub extent: [u32; 2],
    pub mode: AccessMode,
    pub initialized_by: Option<EnvironmentInitializationProof>,
}

/// 本帧实际环境工作归属；SourceCopy不在原Cook计时范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentBatchScope {
    Idle,
    SourceCopy,
    Cook,
}

/// 一批真实资源访问；candidate输出从不进入当前HDR Fragment输入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentBatchGraphPlan {
    pub device_epoch: u64,
    /// 零表示固定fallback；其余是已完成的可见版本。
    pub active_version_id: u64,
    /// 当前可见参数的独立allocation；仅在此device_epoch的ENV账本与配对binding存活期间有意义。
    /// None表示尚无采样tuple，不能由source版本号虚构参数资源。
    pub active_parameters_allocation_id: Option<u64>,
    pub candidate_generation: u64,
    pub batch_id: u64,
    pub scope: EnvironmentBatchScope,
    pub accesses: Vec<EnvironmentGraphAccess>,
}

impl EnvironmentBatchGraphPlan {
    /// 验证访问值的范围/来源与当前工作域，不替代后端完整前缀证明。
    pub(super) fn validate(&self) -> Result<(), super::ProductionGraphError> {
        let invalid = |why: &str| super::ProductionGraphError::InvalidGraph(why.into());
        if self.scope == EnvironmentBatchScope::Idle && !self.accesses.is_empty() {
            return Err(invalid("空环境批不能带候选读写"));
        }
        if self.scope != EnvironmentBatchScope::Idle
            && (self.accesses.is_empty() || self.candidate_generation == 0)
        {
            return Err(invalid("实际环境批必须有候选身份和访问范围"));
        }
        if self.scope == EnvironmentBatchScope::Cook
            && !self.accesses.iter().any(|access| {
                matches!(access.mode, AccessMode::Write | AccessMode::ReadWrite)
                    && access.recipe_index.is_some()
            })
        {
            return Err(invalid("Cook批必须记录实际recipe输出"));
        }
        for access in &self.accesses {
            if access.extent.contains(&0)
                || access.origin[0].checked_add(access.extent[0]).is_none()
                || access.origin[1].checked_add(access.extent[1]).is_none()
                || access.face.is_some_and(|face| face >= 6)
            {
                return Err(invalid("环境批子资源范围无效"));
            }
            if self.scope == EnvironmentBatchScope::SourceCopy
                && (access.role != EnvironmentGraphRole::Panorama
                    || access.mode != AccessMode::Write
                    || access.mip != 0
                    || access.face.is_some()
                    || access.recipe_index.is_some())
            {
                return Err(invalid("源Copy批只允许全景实际行范围写入"));
            }
            let reads = matches!(access.mode, AccessMode::Read | AccessMode::ReadWrite);
            if reads && access.initialized_by.is_none() {
                return Err(invalid("环境候选读取缺少已完成前缀或本批初始化证明"));
            }
            if access.initialized_by == Some(EnvironmentInitializationProof::MappedAtCreation)
                && access.role != EnvironmentGraphRole::RecipeParameters
            {
                return Err(invalid("仅原recipe参数表可凭mapped-at-creation读取"));
            }
        }
        Ok(())
    }
}
