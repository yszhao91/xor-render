//! 同帧JSON以borrowed Serialize逐项写；不把大型ID目录再复制为Value树。
use super::{owner::EncodedState, CanvasCapturedFrame};
use serde::Serialize;
#[derive(Serialize)]
struct Metadata<'a> {
    schema: &'static str,
    view_id: &'a str,
    extent: [u32; 2],
    atlas_rect: [u32; 4],
    target_extent: [u32; 2],
    channels: super::CanvasCaptureChannels,
    submission_sequence: u64,
    frame_index: u64,
    scene_revision: u64,
    identity_generation: u64,
    object_id_sources: Option<&'a [String]>,
    source_sample_count: u32,
    depth_convention: &'static str,
    resolve: &'static str,
    inverse_view_projection: [f32; 16],
    projection_extent: [u32; 2],
    world_origin: [f64; 3],
    maximum_local_error: f64,
    color_space: &'static str,
    hdr_storage_to_scene_linear_rgb: u32,
    aov_scope: &'static str,
    graph_copies: &'a crate::production::OutputCaptureGraphLayout,
}
impl CanvasCapturedFrame {
    pub(super) fn write_metadata(
        &self,
        w: impl std::io::Write,
    ) -> Result<(), super::CanvasCaptureError> {
        let state = self.owner.encoded.lock().expect("读回后不可变元数据");
        write(w, self, &state).map_err(|e| super::CanvasCaptureError::Io(std::io::Error::other(e)))
    }
}
fn write(
    w: impl std::io::Write,
    f: &CanvasCapturedFrame,
    s: &EncodedState,
) -> serde_json::Result<()> {
    let m = s.metadata.as_ref().expect("同帧输出已完整编码");
    let r = m.rect;
    serde_json::to_writer(
        w,
        &Metadata {
            schema: "xor-canvas-output/1",
            view_id: &m.view_id,
            extent: [r.width, r.height],
            atlas_rect: [r.x, r.y, r.width, r.height],
            target_extent: m.target_extent,
            channels: f.request.channels,
            submission_sequence: f.submission_sequence(),
            frame_index: m.frame_index,
            scene_revision: m.scene_revision,
            identity_generation: m.identity_generation,
            object_id_sources: s.ids.as_deref(),
            source_sample_count: m.source_sample_count,
            depth_convention: match m.depth_convention {
                crate::canvas_wgpu::CanvasDepthConvention::ReverseZeroToOne => {
                    "ReverseZeroToOne: near=1 far=0 background=0; nonlinear; coverage requires ObjectID/normal"
                }
                _ => "StandardZeroToOne: near=0 far=1",
            },
            resolve: "NearestDepthSample; lowest sample tie",
            inverse_view_projection: m.inverse_view_projection,
            projection_extent: m.projection_extent,
            world_origin: m.world_frame.origin(),
            maximum_local_error: m.world_frame.maximum_local_error(),
            color_space: "PNG actual sRGB8 after Tone/AA; EXR FLOAT scene-linear RGB = stored HALF RGB x64 once; unscaled Alpha; before exposure/Bloom/Tone (not HDR display encoding)",
            hdr_storage_to_scene_linear_rgb: 64,
            aov_scope: "Opaque/Mask nearest base normal/roughness and source token; sky/Blend/tool overlays excluded",
            graph_copies: s.graph.as_ref().expect("实际输出图").layout(),
        },
    )
}
