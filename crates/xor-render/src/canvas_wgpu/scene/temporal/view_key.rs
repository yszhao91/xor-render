//! logical view身份与已解析投影域；连续camera TRS不重置，slot重排按旧ID查找。
use crate::{
    canvas::{CanvasVisibilityDistance, RenderCanvasProfile},
    canvas_scene::CanvasProjection,
    canvas_wgpu::views::FrameViewsPlan,
    canvas_world::CanvasWorldFrame,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ViewKey {
    pub id: String,
    pub cut: u64,
    pub hlod_cut: [u8; 32],
    /// actual/cropped P的16词；作者参数摘要不足以认证完整裁剪偏移。
    pub projection: [u32; 16],
    pub extent: [u32; 4],
    pub profile: u8,
    pub mask: u32,
    pub distance: u32,
    pub inherited: bool,
}
#[derive(Clone, Debug)]
pub(super) struct TemporalView {
    pub key: ViewKey,
    pub slot: u32,
    pub vp: [[f32; 4]; 4],
    pub inverse_vp: [[f32; 4]; 4],
    pub rect: [u32; 4],
    pub jitter: [f32; 2],
    pub depth_params: [f32; 4],
    pub taa: bool,
    /// 仅尾Capture按本帧真实raw-cube背景owner/绑定事实冻结，Preview不得世界重投影。
    pub sky_history: bool,
    pub cloud: Option<super::color::CloudHistory>,
    pub motion: bool,
    pub lod: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FrameHistoryKey {
    pub catalog_epoch: u64,
    pub origin: [u64; 3],
    pub storage: bool,
    pub source_count: u32,
    pub raw_epoch: u64,
}
pub(super) fn frame_key(
    epoch: u64,
    world: CanvasWorldFrame,
    storage: bool,
    count: u32,
    raw_epoch: u64,
) -> FrameHistoryKey {
    FrameHistoryKey {
        catalog_epoch: epoch,
        origin: world.origin().map(f64::to_bits),
        storage,
        source_count: count,
        raw_epoch,
    }
}
pub(super) fn views(plan: &FrameViewsPlan) -> Vec<TemporalView> {
    plan.views()
        .iter()
        .zip(plan.requests())
        .map(|(view, request)| {
            let columns = super::super::view_params::columns(view.camera.projection());
            let projection = std::array::from_fn(|index| columns[index / 4][index % 4].to_bits());
            let original = view.camera.projection_extent();
            TemporalView {
                key: ViewKey {
                    id: request.id.clone(),
                    cut: view.cut_revision,
                    hlod_cut: [0; 32],
                    projection,
                    extent: [original[0], original[1], view.rect.width, view.rect.height],
                    profile: match view.profile {
                        RenderCanvasProfile::Scene3D => 0,
                        RenderCanvasProfile::Game => 1,
                        RenderCanvasProfile::Cad => 2,
                        _ => 3,
                    },
                    mask: view.cull_mask,
                    distance: match view.visibility_distance {
                        CanvasVisibilityDistance::Disabled => 0,
                        CanvasVisibilityDistance::MaxDistance(value) => value.to_bits(),
                    },
                    inherited: view.inherited_camera,
                },
                slot: view.output_slot,
                vp: super::super::view_params::columns(view.raster_camera().view_projection()),
                inverse_vp: super::super::view_params::columns(
                    view.raster_camera().inverse_view_projection(),
                ),
                rect: [view.rect.x, view.rect.y, view.rect.width, view.rect.height],
                jitter: view.raster_jitter_pixels(),
                depth_params: match view.camera.scene_camera().projection {
                    CanvasProjection::Perspective { near, far, .. } => [near, far, 0.0, 0.0],
                    CanvasProjection::Orthographic { near, far, .. } => [near, far, 1.0, 0.0],
                },
                taa: view.temporal_aa,
                sky_history: false,
                cloud: None,
                motion: view.auxiliary_outputs.motion_vectors,
                lod: false,
            }
        })
        .collect()
}
pub(super) fn previous_view<'a>(
    current: &TemporalView,
    previous: &'a [TemporalView],
) -> Option<&'a TemporalView> {
    if !current.motion || current.key.id.is_empty() {
        return None;
    }
    let mut matches = previous
        .iter()
        .filter(|p| p.motion && p.key == current.key && p.lod == current.lod);
    let value = matches.next()?;
    matches.next().is_none().then_some(value)
}
