//! 原caster/Count/影几何/空间计划按原顺序纯搬迁，给常规入口留结构预算。
use super::super::SceneFrame;
use crate::canvas_wgpu::{scene::*, views::FrameViewsPlan, CanvasRenderError};
pub(super) struct SurfacePlans {
    pub caster_plan: SceneShadowCasterPlan,
    pub draw_count_plan: SceneDrawCountPlan,
    pub shadow_geometry_plan: ShadowGeometryFramePlan,
    pub spatial_maintenance: SpatialMaintenancePlan,
    pub spatial_frame: SpatialFramePlan,
}
pub(super) fn plan(
    frame: &SceneFrame<'_>,
    device: &wgpu::Device,
    scene_plan: &SceneUpdatePlan,
    lod_plan: &SceneLodPlan,
    views: &FrameViewsPlan,
    shadow_plan: &ShadowFamiliesPlan,
    refresh_lighting: bool,
) -> Result<SurfacePlans, CanvasRenderError> {
    let caster_plan =
        frame
            .renderer
            .plan_scene_shadow_casters(device, scene_plan, views, shadow_plan)?;
    let draw_count_plan = frame.renderer.plan_scene_draw_count(
        device,
        scene_plan,
        lod_plan,
        views,
        frame.display_style,
    )?;
    let shadow_geometry_plan = frame.renderer.plan_scene_shadow_geometry(
        scene_plan,
        views,
        shadow_plan,
        frame.snapshot,
        refresh_lighting,
    )?;
    let (spatial_maintenance, spatial_frame) =
        super::spatial::plan(frame.renderer, device, scene_plan, views);
    Ok(SurfacePlans {
        caster_plan,
        draw_count_plan,
        shadow_geometry_plan,
        spatial_maintenance,
        spatial_frame,
    })
}
