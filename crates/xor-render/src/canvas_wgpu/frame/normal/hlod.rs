//! 借原资产候选的实际材质库与同一次源变更集合，避免第二份作者Scene。
use super::{super::SceneFrame, planning::AssetUpdatePlan};
use crate::canvas_wgpu::{
    scene::{HlodFrameInputs, HlodFramePlan, SceneLodPlan, SceneUpdatePlan},
    views::FrameViewsPlan,
    CanvasRenderError,
};
pub(super) fn plan(
    frame: &SceneFrame<'_>,
    device: &wgpu::Device,
    scene: &SceneUpdatePlan,
    lod: &SceneLodPlan,
    views: &FrameViewsPlan,
    assets: Option<&AssetUpdatePlan>,
) -> Result<HlodFramePlan, CanvasRenderError> {
    let materials = match assets {
        Some(AssetUpdatePlan::Assets(p)) => Some(p.hlod_material_library()),
        _ => None,
    };
    frame.renderer.plan_scene_hlod(
        device,
        scene,
        lod,
        HlodFrameInputs {
            scene: frame.snapshot,
            assets: frame.assets,
            materials,
            views,
            assets_changed: *frame.assets_dirty,
            refresh_sources: *frame.scene_dirty || scene.catalog_changed(),
            changed_objects: &*frame.pending_instances,
        },
    )
}
