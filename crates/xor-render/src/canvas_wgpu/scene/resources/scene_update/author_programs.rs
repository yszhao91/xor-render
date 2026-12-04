//! 只借同未来场景目录；既不重编作者图，也不扫描稳定帧全部对象。
use super::SceneUpdatePlan;
use crate::canvas_wgpu::{
    scene::{SceneRenderer, material_programs::AuthorSceneDemand, pipeline::MainLayerDemand},
    views::FrameViewsPlan,
};
impl SceneUpdatePlan {
    pub(in crate::canvas_wgpu) fn author_program_demand(
        &self,
        current: &SceneRenderer,
        views: &FrameViewsPlan,
        actual: MainLayerDemand,
    ) -> AuthorSceneDemand {
        AuthorSceneDemand::from_mesh(self.mesh(current), views, actual)
    }
}
