//! 全批view原子预检；旧全继承请求保留截断和重复身份的兼容语义。
use super::{invalid, ViewCamera};
use crate::{
    canvas::{
        CanvasAuxiliaryOutputs, PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest,
    },
    canvas_wgpu::{camera::OrbitCamera, CanvasRenderError},
};

#[derive(Debug, Clone, Copy)]
pub(in crate::canvas_wgpu) struct FrameView {
    pub output_slot: u32,
    pub rect: PhysicalCanvasRect,
    pub profile: RenderCanvasProfile,
    pub camera: ViewCamera,
    pub cull_mask: u32,
    pub cut_revision: u64,
    pub inherited_camera: bool,
    pub visibility_distance: crate::canvas::CanvasVisibilityDistance,
    /// 真实效果的有效需求；TAA的内部共享输出不冒充作者请求。
    pub auxiliary_outputs: CanvasAuxiliaryOutputs,
    pub requested_auxiliary_outputs: CanvasAuxiliaryOutputs,
    pub temporal_aa: bool,
    pub(super) interaction_highlights: bool,
    pub(super) raster_camera: ViewCamera,
    pub(super) raster_jitter_pixels: [f32; 2],
    #[cfg(test)]
    pub(super) original_rect: PhysicalCanvasRect,
}
impl FrameView {
    pub(in crate::canvas_wgpu) fn editor_interaction(self) -> bool {
        matches!(
            self.profile,
            RenderCanvasProfile::Scene3D | RenderCanvasProfile::Cad
        )
    }
}

#[derive(Debug)]
pub(in crate::canvas_wgpu) struct FrameViewsPlan {
    requests: Vec<RenderCanvasRequest>,
    pub(super) views: Vec<FrameView>,
    independent: bool,
    /// 只有已启用世界网格的编辑视口才延长主深度寿命。
    pub(in crate::canvas_wgpu) guide_depth: bool,
}

impl FrameViewsPlan {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn plan(
        requests: &[RenderCanvasRequest],
        host_extent: [u32; 2],
        default_camera: &OrbitCamera,
        default_mask: u32,
    ) -> Result<Self, CanvasRenderError> {
        Self::plan_for_renderer(
            requests,
            host_extent,
            default_camera,
            default_mask,
            crate::production::TemporalAaMode::Disabled,
            0,
        )
    }
    #[cfg(test)]
    /// 时序需求在裁剪/身份/16视图准入前固定，不让兼容截断吞掉无效身份。
    pub(in crate::canvas_wgpu) fn plan_for_renderer(
        requests: &[RenderCanvasRequest],
        host_extent: [u32; 2],
        default_camera: &OrbitCamera,
        default_mask: u32,
        temporal_aa: crate::production::TemporalAaMode,
        ordinal: u64,
    ) -> Result<Self, CanvasRenderError> {
        Self::plan_for_effects_inner(
            requests,
            host_extent,
            default_camera,
            default_mask,
            temporal_aa,
            ordinal,
            false,
        )
    }

    pub(super) fn plan_for_effects_inner(
        requests: &[RenderCanvasRequest],
        host_extent: [u32; 2],
        default_camera: &OrbitCamera,
        default_mask: u32,
        temporal_aa: crate::production::TemporalAaMode,
        ordinal: u64,
        screen_ao: bool,
    ) -> Result<Self, CanvasRenderError> {
        let independent = requests.iter().any(|r| r.view_camera.is_some());
        // 请求共享附件时也必须有稳定且互不重叠的有效身份；相机继承语义保持原样。
        let strict_identity = ((screen_ao
            || temporal_aa != crate::production::TemporalAaMode::Disabled)
            && requests.iter().any(|r| {
                r.profile != RenderCanvasProfile::Cad
                    && renderable(r)
                    && r.rect.clipped(host_extent[0], host_extent[1]).is_some()
            }))
            || independent
            || requests.iter().any(|r| {
                renderable(r)
                    && !r.auxiliary_outputs.is_empty()
                    && r.rect.clipped(host_extent[0], host_extent[1]).is_some()
            });
        let mut result = Self {
            requests: Vec::with_capacity(requests.len().min(16)),
            views: Vec::with_capacity(requests.len().min(16)),
            independent,
            guide_depth: false,
        };
        for request in requests.iter().filter(|r| renderable(r)) {
            let Some(rect) = request.rect.clipped(host_extent[0], host_extent[1]) else {
                continue;
            };
            if result.views.len() == 16 {
                if !strict_identity {
                    break;
                }
                return Err(invalid(&request.id, "严格身份的有效视图不能超过16个"));
            }
            if strict_identity {
                if request.id.is_empty() || result.requests.iter().any(|r| r.id == request.id) {
                    return Err(invalid(&request.id, "有效view身份必须非空且唯一"));
                }
                if result.views.iter().any(|v| overlaps(v.rect, rect)) {
                    return Err(invalid(&request.id, "有效view区域不能重叠"));
                }
            }
            let extent = [request.rect.width, request.rect.height];
            let visibility_distance = request
                .view_camera
                .map_or(crate::canvas::CanvasVisibilityDistance::Disabled, |value| {
                    value.visibility_distance
                });
            visibility_distance.validate().map_err(|_| {
                invalid(&request.id, "可见距离必须是有限且严格大于零的世界单位数值")
            })?;
            if request.profile == RenderCanvasProfile::Cad && !visibility_distance.is_disabled() {
                return Err(invalid(&request.id, "CAD工具视图不接受距离剔除政策"));
            }
            let (cull_mask, cut_revision) =
                request.view_camera.map_or((default_mask, 0), |value| {
                    (value.camera.cull_mask.bits(), value.cut_revision)
                });
            // 兼容全None历史渲染仍以clipped aspect求VP；独立模式保留原像素投影。
            let camera = if !independent {
                ViewCamera::from_orbit(default_camera, [rect.width, rect.height])
            } else {
                let camera = request.view_camera.map_or_else(
                    || ViewCamera::from_orbit(default_camera, extent),
                    |value| ViewCamera::from_scene(value.camera, extent),
                );
                camera.and_then(|camera| camera.cropped(request.rect, rect))
            };
            let camera = camera.map_err(|error| match error {
                CanvasRenderError::InvalidCanvasView { reason, .. } => invalid(&request.id, reason),
                other => other,
            })?;
            result.views.push(FrameView {
                output_slot: result.views.len() as u32,
                rect,
                profile: request.profile,
                camera,
                cull_mask,
                cut_revision,
                inherited_camera: request.view_camera.is_none(),
                visibility_distance,
                auxiliary_outputs: request.auxiliary_outputs,
                requested_auxiliary_outputs: request.auxiliary_outputs,
                temporal_aa: false,
                interaction_highlights: true,
                raster_camera: camera,
                raster_jitter_pixels: [0.0; 2],
                #[cfg(test)]
                original_rect: request.rect,
            });
            let mut clipped = request.clone();
            clipped.rect = rect;
            result.requests.push(clipped);
        }
        Ok(result.with_temporal_aa(temporal_aa, ordinal))
    }
    pub(in crate::canvas_wgpu) fn views(&self) -> &[FrameView] {
        &self.views
    }
    pub(in crate::canvas_wgpu) fn requests(&self) -> &[RenderCanvasRequest] {
        &self.requests
    }
    pub(in crate::canvas_wgpu) fn isolates_post(&self) -> bool {
        self.is_independent()
    }
    pub(in crate::canvas_wgpu) fn is_independent(&self) -> bool {
        self.independent
    }
    pub(in crate::canvas_wgpu) fn has_renderable_views(&self) -> bool {
        !self.views.is_empty()
    }
    /// 仅合并已裁剪、已准入的有效视图，不让无效请求产生附件资源。
    pub(in crate::canvas_wgpu) fn auxiliary_outputs(&self) -> CanvasAuxiliaryOutputs {
        self.views
            .iter()
            .fold(CanvasAuxiliaryOutputs::NONE, |a, v| {
                a.union(v.auxiliary_outputs)
            })
    }
}

fn renderable(request: &RenderCanvasRequest) -> bool {
    matches!(
        request.profile,
        RenderCanvasProfile::Scene3D | RenderCanvasProfile::Game | RenderCanvasProfile::Cad
    )
}
pub(super) fn overlaps(a: PhysicalCanvasRect, b: PhysicalCanvasRect) -> bool {
    u64::from(a.x) < u64::from(b.x) + u64::from(b.width)
        && u64::from(b.x) < u64::from(a.x) + u64::from(a.width)
        && u64::from(a.y) < u64::from(b.y) + u64::from(b.height)
        && u64::from(b.y) < u64::from(a.y) + u64::from(a.height)
}
