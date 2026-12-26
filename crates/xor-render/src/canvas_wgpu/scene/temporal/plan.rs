//! 正常/恢复的未来来源纯计划；先联合收费，再创建候选资源。
use super::{
    budget::{TemporalLayout, TemporalLeases, overflow, validate_capture_limits},
    color::{TemporalColorInputs, TemporalColorPlan},
    snapshot::TemporalState,
    view_key::{self, FrameHistoryKey, TemporalView},
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    uploads::{DeferredStagingPlan, FrameUploads},
    views::FrameViewsPlan,
};
use crate::canvas_world::CanvasWorldFrame;
use crate::production::{
    TemporalColorGraphLayout, TemporalGraphBuffer, TemporalGraphBufferUsage, TemporalGraphLayout,
};
use std::sync::{Arc, atomic::Ordering};

pub(in crate::canvas_wgpu) struct SceneTemporalPlan {
    pub(super) epoch: u64,
    pub(super) color_epoch: u64,
    pub(super) frame: Option<PlannedFrame>,
    graph: Arc<TemporalGraphLayout>,
    color_graph: Arc<TemporalColorGraphLayout>,
}
pub(super) enum PlannedFrame {
    Gap,
    Motion(Box<PlannedMotion>),
}
pub(super) struct PlannedMotion {
    pub layout: TemporalLayout,
    pub key: FrameHistoryKey,
    pub views: Vec<TemporalView>,
    pub leases: TemporalLeases,
    pub staging: DeferredStagingPlan,
    pub color: Option<TemporalColorPlan>,
}
impl SceneTemporalPlan {
    /// capture参数创建时冷初始化；全部Temporal Copy独立，不进入原上传日志。
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        0
    }
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        matches!(&self.frame,Some(PlannedFrame::Motion(m)) if m.key.storage)
    }
    pub(in crate::canvas_wgpu) fn graph_layout(&self) -> &Arc<TemporalGraphLayout> {
        &self.graph
    }
    pub(in crate::canvas_wgpu) fn color_graph_layout(&self) -> &Arc<TemporalColorGraphLayout> {
        &self.color_graph
    }
    /// 与颜色图目录同版的七个原target票据；图缓存保留它们时全部活owner仍收费。
    pub(in crate::canvas_wgpu) fn color_resource_leases(
        &self,
    ) -> Vec<crate::canvas_wgpu::resource_budget::ResourceLease> {
        match &self.frame {
            Some(PlannedFrame::Motion(frame)) => frame
                .color
                .as_ref()
                .map_or_else(Vec::new, TemporalColorPlan::resource_leases),
            _ => Vec::new(),
        }
    }
}
/// 同一次已解析view/设备资格贯穿正常和恢复计划，避免多参或二次解析。
pub(in crate::canvas_wgpu) struct TemporalFrameInputs<'a> {
    pub views: &'a FrameViewsPlan,
    pub world: CanvasWorldFrame,
    pub vertex_storage: bool,
    pub color: TemporalColorInputs,
}
pub(super) struct PlanInputs<'a> {
    pub views: &'a FrameViewsPlan,
    pub world: CanvasWorldFrame,
    pub sources: u64,
    pub storage: bool,
    pub changed: bool,
    pub vertex_storage: bool,
    pub color: TemporalColorInputs,
}
impl TemporalState {
    pub(super) fn plan(
        &self,
        device: &wgpu::Device,
        uploads: &FrameUploads<'_>,
        input: PlanInputs<'_>,
        scene_budget: &crate::canvas_wgpu::resource_budget::ResourceBudget,
        target_budget: &crate::canvas_wgpu::resource_budget::ResourceBudget,
        pool: &mut crate::canvas_wgpu::scene::targets::AttachmentPool,
    ) -> Result<SceneTemporalPlan, CanvasRenderError> {
        let epoch = if input.changed {
            self.catalog_epoch.checked_add(1).ok_or_else(overflow)?
        } else {
            self.catalog_epoch
        };
        let color_epoch = if input.color.shading_changed {
            self.color_epoch.checked_add(1).ok_or_else(overflow)?
        } else {
            self.color_epoch
        };
        if !input.views.has_renderable_views() {
            return Ok(SceneTemporalPlan {
                epoch,
                color_epoch,
                frame: None,
                graph: Arc::new(TemporalGraphLayout::default()),
                color_graph: Arc::new(TemporalColorGraphLayout::default()),
            });
        }
        if !input.views.auxiliary_outputs().motion_vectors {
            if input.views.has_temporal_aa_views() {
                return Err(CanvasRenderError::ProgramPreparationFailed {
                    stage: "TAA有效请求",
                    reason: "TAA必须使用同帧有效motion/depth/ID附件".into(),
                });
            }
            return Ok(SceneTemporalPlan {
                epoch,
                color_epoch,
                frame: Some(PlannedFrame::Gap),
                graph: Arc::new(TemporalGraphLayout::default()),
                color_graph: Arc::new(TemporalColorGraphLayout::default()),
            });
        }
        let limits = device.limits();
        validate_capture_limits(&limits, input.storage, input.vertex_storage)?;
        let layout = TemporalLayout::new(&limits, input.sources, input.storage)?;
        let leases =
            TemporalLeases::admit(layout, scene_budget, target_budget, pool, input.storage)?;
        let staging = uploads.plan_deferred(layout.view_bytes)?;
        let color = TemporalColorPlan::plan(
            device,
            uploads,
            input.views,
            input.color,
            color_epoch,
            target_budget,
            pool,
        )?;
        let color_graph = color.as_ref().map_or_else(
            || Arc::new(TemporalColorGraphLayout::default()),
            |plan| plan.graph().clone(),
        );
        let descriptor = |lease: &crate::canvas_wgpu::resource_budget::ResourceLease, usage| {
            TemporalGraphBuffer {
                allocation_id: lease.id(),
                logical_bytes: lease.bytes(),
                usage,
            }
        };
        let motion_mask = input
            .views
            .views()
            .iter()
            .filter(|v| v.auxiliary_outputs.motion_vectors)
            .fold(0u32, |mask, v| mask | (1u32 << v.output_slot));
        let graph = TemporalGraphLayout::new(
            input.storage,
            motion_mask,
            [
                descriptor(
                    &leases.candidate,
                    TemporalGraphBufferUsage::StorageCopySourceDestination,
                ),
                descriptor(
                    &leases.input,
                    TemporalGraphBufferUsage::StorageCopyDestination,
                ),
                descriptor(
                    &leases.uniform,
                    TemporalGraphBufferUsage::UniformCopyDestination,
                ),
            ],
            leases
                .capture
                .as_ref()
                .map(|l| descriptor(l, TemporalGraphBufferUsage::UniformCopyDestination)),
        )
        .map_err(|e| CanvasRenderError::ProgramPreparationFailed {
            stage: "Temporal纯FrameGraph目录",
            reason: e.to_string(),
        })?;
        Ok(SceneTemporalPlan {
            epoch,
            color_epoch,
            color_graph,
            graph: Arc::new(graph),
            frame: Some(PlannedFrame::Motion(Box::new(PlannedMotion {
                layout,
                key: view_key::frame_key(
                    epoch,
                    input.world,
                    input.storage,
                    layout.sources,
                    self.submitted.raw_epoch.load(Ordering::Acquire),
                ),
                views: {
                    let mut views = view_key::views(input.views);
                    if let [view] = views.as_mut_slice() {
                        view.cloud = input.color.cloud;
                    }
                    views
                },
                leases,
                staging,
                color,
            }))),
        })
    }
}
