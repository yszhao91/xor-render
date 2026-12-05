//! 已成功编码的同帧输出借用；不公开可被下一帧重写的持久附件快照。
use super::SceneRenderer;
use crate::canvas_wgpu::{
    views::FrameViewsPlan, CanvasDepthConvention, CanvasSurfaceOutputMetadata,
    CanvasSurfaceResolve, WgpuCanvasSurfaceOutput,
};

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn borrow_surface_outputs<'a>(
        &'a self,
        views: &FrameViewsPlan,
        scene_revision: u64,
        world_frame: crate::canvas_world::CanvasWorldFrame,
        metadata_only: bool,
    ) -> Vec<WgpuCanvasSurfaceOutput<'a>> {
        if !views.has_renderable_views() || (views.auxiliary_outputs().is_empty() && !metadata_only)
        {
            return Vec::new();
        }
        let targets = self.targets.as_ref().expect("共享输出的当前有效附件");
        let auxiliary = targets.auxiliary.as_ref();
        // 同帧元数据只能描述与主目标同版的实际源，不借旧尺寸或旧采样数。
        debug_assert!(
            auxiliary.is_none_or(|a| a.extent == [targets.width, targets.height]
                && a.sample_count() == targets.scene_sample_count())
        );
        let hdr = self.author_post_hdr_source().unwrap_or_else(|| {
            self.temporal_color_bindings().map_or_else(
                || targets.linear_hdr_source(),
                |c| c.candidate_color_source(),
            )
        });
        views
            .views()
            .iter()
            .zip(views.requests())
            .filter_map(|(view, request)| {
                let requested = view.requested_auxiliary_outputs;
                if requested.is_empty() && !metadata_only {
                    return None;
                }
                let identity = self
                    .surface_identity
                    .as_ref()
                    .filter(|_| requested.object_id);
                Some(WgpuCanvasSurfaceOutput {
                    metadata: CanvasSurfaceOutputMetadata {
                        view_id: request.id.clone(),
                        rect: view.rect,
                        target_extent: [targets.width, targets.height],
                        projection_extent: view.camera.projection_extent(),
                        frame_index: self.diagnostics.frame_index,
                        scene_revision,
                        identity_generation: identity.map_or(0, |owner| owner.generation()),
                        requested,
                        source_sample_count: targets.scene_sample_count(),
                        depth_convention: CanvasDepthConvention::ReverseZeroToOne,
                        resolve: CanvasSurfaceResolve::NearestDepthSample,
                        motion_convention: crate::canvas_wgpu::output_consumer::CanvasMotionVectorConvention::CurrentMinusPreviousViewUv,
                        inverse_view_projection: columns(view.raster_camera().inverse_view_projection()),
                        world_frame,
                    },
                    depth: requested.depth.then(|| auxiliary.and_then(|a|a.depth())).flatten(),
                    normal_roughness: requested
                        .normal_roughness
                        .then(|| auxiliary.and_then(|a|a.normal_roughness()))
                        .flatten(),
                    object_id: requested.object_id.then(|| auxiliary.and_then(|a|a.object_id())).flatten(),
                    motion_vectors: requested.motion_vectors.then(|| auxiliary.and_then(|a|a.motion_vectors())).flatten(),
                    linear_hdr: Some(hdr),
                    aov_leases: [super::targets::AttachmentRole::AuxiliaryDepth, super::targets::AttachmentRole::AuxiliaryNormal, super::targets::AttachmentRole::AuxiliaryId].map(|role|auxiliary.and_then(|a|a.allocation(role)).map(|o|o.lease())),
                    identity_lease: identity.map(|o|o.output_lease()),
                    source_objects: identity.map(|owner| owner.lookup()),
                })
            })
            .collect()
    }
}
fn columns(matrix: rcmg_core::Mat4) -> [f32; 16] {
    let columns = [
        matrix.x_axis.to_array(),
        matrix.y_axis.to_array(),
        matrix.z_axis.to_array(),
        matrix.w_axis.to_array(),
    ];
    std::array::from_fn(|index| columns[index / 4][index % 4])
}
