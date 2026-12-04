//! 程序容量选择先于联合图；丢弃尚未创建目录票据后才规划旧完整灯集合。
use super::{LightFramePlan, LightPlanningBase};
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{
        CanvasRenderError,
        scene::{SceneProgramDemand, SceneRenderer},
        views::FrameViewsPlan,
    },
};
impl LightFramePlan {
    pub(in crate::canvas_wgpu) fn select_current_programs(
        self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
        refresh: bool,
        programs: (
            &mut SceneProgramDemand,
            &super::super::material_programs::AuthorSceneDemand,
        ),
    ) -> Result<Self, CanvasRenderError> {
        let (demand, author) = programs;
        if !self.needs_program()
            || renderer.select_light_directory_programs(device, *demand, author)?
        {
            return Ok(self);
        }
        drop(self);
        let baseline = renderer.plan_light_frame_with_policy(
            device,
            scene,
            views,
            LightPlanningBase::Current { refresh },
            false,
        )?;
        demand.light_directory = false;
        Ok(baseline)
    }
}
