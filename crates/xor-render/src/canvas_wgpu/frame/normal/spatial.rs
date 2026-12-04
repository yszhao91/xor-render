//! 同原SceneUpdatePlan的空间域准入；根目录/候选票据先于业务Scope。
use crate::canvas_wgpu::{
    scene::{SceneRenderer, SceneUpdatePlan, SpatialFramePlan, SpatialMaintenancePlan},
    views::FrameViewsPlan,
};
pub(super) fn plan(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    future: &SceneUpdatePlan,
    views: &FrameViewsPlan,
) -> (SpatialMaintenancePlan, SpatialFramePlan) {
    let maintenance = renderer.plan_spatial_maintenance(device, future, views);
    let frame = renderer.plan_spatial_frame(device, future, views, &maintenance);
    (maintenance, frame)
}
