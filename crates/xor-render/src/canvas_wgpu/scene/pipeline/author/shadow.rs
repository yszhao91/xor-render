//! 作者遮罩沿原Shadow位置、材质绑定与数量Owner；只缓存实际缺失的PSO。
mod drawing;
mod factory;
mod preparation;
use super::*;
use crate::canvas_wgpu::scene::material_programs::ProgramShaderSource;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct AuthorShadowDemand {
    pub directional: bool,
    pub directional_visible: bool,
    pub local: bool,
    pub local_visible: bool,
}
/// 光源/级联/face共用原矩阵行；镜像仅改变单面绕序，双面共用一个槽。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ShadowKey {
    pub(super) program: [u8; 32],
    local: bool,
    visible: bool,
    wind: bool,
    raster: u8,
}
pub(super) struct ShadowFamily {
    pipeline: wgpu::RenderPipeline,
    pub(super) owner: Arc<AuthorProgramOwner>,
}
struct PendingShadow {
    program: Arc<CompiledMaterialProgram>,
    source: ProgramShaderSource,
    missing: Vec<ShadowKey>,
}
type ShadowSnapshot = ([u8; 32], AuthorShadowDemand);
pub(super) struct ShadowCandidate {
    pub(super) variants: BTreeMap<ShadowKey, Arc<ShadowFamily>>,
    pub(super) masks: BTreeSet<[u8; 32]>,
    pub(super) snapshot: ShadowSnapshot,
}
pub(super) struct ShadowStage {
    pending: Vec<PendingShadow>,
    masks: BTreeSet<[u8; 32]>,
    count: u32,
    snapshot: ShadowSnapshot,
}
impl crate::canvas_wgpu::scene::SceneRenderer {
    /// 与原caster准备条件相同；不按主图profile过滤只投影或隐藏的caster。
    pub(in crate::canvas_wgpu::scene) fn author_shadow_demand(
        &self,
        demand: crate::canvas_wgpu::scene::program_preparation::SceneProgramDemand,
    ) -> AuthorShadowDemand {
        AuthorShadowDemand {
            directional: demand.directional_shadows,
            directional_visible: demand.directional_shadows && demand.casters,
            local: demand.local_shadows,
            local_visible: demand.local_shadows
                && self.config.gpu_visibility
                && self.shadow_casters_enabled,
        }
    }
}
