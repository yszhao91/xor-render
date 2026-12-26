//! Scene内部窄桥；未来mesh仅借用一次，不把Scene私有字段向外整体放宽。
use super::{
    bindings::TemporalBindingsSnapshot,
    capture::TemporalCaptureProgram,
    plan::{PlanInputs, PlannedFrame, SceneTemporalPlan, TemporalFrameInputs},
    snapshot::{
        MotionCandidate, OwnedBuffer, PendingFrame, TemporalSnapshot, TemporalSubmittedState,
    },
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{
        SceneRenderer,
        resources::{SceneResourcePlan, SceneUpdatePlan},
    },
    uploads::FrameUploads,
};
use std::sync::Arc;
use std::sync::atomic::Ordering;

impl SceneRenderer {
    /// 只在本次实际Render图commit后替换；NoRender调用者保留旧目录票据。
    pub(in crate::canvas_wgpu) fn commit_temporal_color_graph_owners(
        &mut self,
        owners: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    ) {
        self.temporal_color_graph_owners = owners;
    }
    pub(in crate::canvas_wgpu::scene) fn temporal_catalog_epoch(&self) -> u64 {
        self.temporal.catalog_epoch
    }
    pub(in crate::canvas_wgpu) fn temporal_owner(&self) -> Arc<TemporalSubmittedState> {
        self.temporal.submitted.clone()
    }
    /// 成功raw Render无真实提交回执，保守隔断连续性；不发布候选，也不删除旧收费owner。
    pub(in crate::canvas_wgpu) fn invalidate_untracked_history(&mut self) {
        let owner = &self.temporal.submitted;
        if owner
            .raw_epoch
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
                value.checked_add(1)
            })
            .is_err()
        {
            // 私有身份域耗尽后永久invalid，不能回绕借用旧世代。
            owner.raw_exhausted.store(true, Ordering::Release);
        }
        self.temporal.pending = None;
        self.wind.pending = None;
    }
    pub(in crate::canvas_wgpu) fn temporal_capture_prepared(&self) -> bool {
        self.temporal.capture_program.is_some()
    }
    /// 根统一原ProgramBudget先收1个Compute PSO；此处只创建候选、不发布。
    pub(in crate::canvas_wgpu) fn stage_temporal_capture_program(
        &self,
        device: &wgpu::Device,
    ) -> Result<Option<Arc<TemporalCaptureProgram>>, CanvasRenderError> {
        if self.temporal_capture_prepared() {
            return Ok(None);
        }
        // 唯一调用方的完整程序候选事务已捕获同设备三类错误；此处不能嵌套同步等待。
        Ok(Some(TemporalCaptureProgram::new(device)))
    }
    pub(in crate::canvas_wgpu) fn publish_temporal_capture_program(
        &mut self,
        program: Option<Arc<TemporalCaptureProgram>>,
    ) {
        if let Some(program) = program {
            self.temporal.capture_program = Some(program);
        }
    }
    pub(in crate::canvas_wgpu) fn plan_scene_temporal(
        &mut self,
        device: &wgpu::Device,
        uploads: &FrameUploads<'_>,
        future: &SceneUpdatePlan,
        input: TemporalFrameInputs<'_>,
    ) -> Result<SceneTemporalPlan, CanvasRenderError> {
        self.temporal.plan(
            device,
            uploads,
            PlanInputs {
                views: input.views,
                world: input.world,
                sources: future.mesh(self).instances.len() as u64,
                storage: self.pipelines.storage_instances,
                changed: future.catalog_changed(),
                vertex_storage: input.vertex_storage,
                color: input.color,
            },
            self.instance_buffers.resource_budget(),
            &self.target_budget,
            &mut self.target_pool,
        )
    }
    pub(in crate::canvas_wgpu) fn plan_recovery_temporal(
        &mut self,
        device: &wgpu::Device,
        uploads: &FrameUploads<'_>,
        future: &SceneResourcePlan,
        input: TemporalFrameInputs<'_>,
    ) -> Result<SceneTemporalPlan, CanvasRenderError> {
        self.temporal.plan(
            device,
            uploads,
            PlanInputs {
                views: input.views,
                world: input.world,
                sources: future.mesh().instances.len() as u64,
                storage: self.pipelines.storage_instances,
                changed: true,
                vertex_storage: input.vertex_storage,
                color: input.color,
            },
            self.instance_buffers.resource_budget(),
            &self.target_budget,
            &mut self.target_pool,
        )
    }
    pub(in crate::canvas_wgpu) fn commit_temporal(
        &mut self,
        device: &wgpu::Device,
        plan: SceneTemporalPlan,
    ) {
        self.temporal.catalog_epoch = plan.epoch;
        self.temporal.color_epoch = plan.color_epoch;
        self.temporal.pending = plan.frame.map(|frame| match frame {
            PlannedFrame::Gap => PendingFrame::Gap,
            PlannedFrame::Motion(plan) => {
                let layout = plan.layout;
                // 必须在同帧commit_scene_lod后消费；mask/count冻结为实际Select消费者。
                let mask = self
                    .lod_active_views
                    .iter()
                    .enumerate()
                    .fold(0u32, |mask, (slot, active)| {
                        mask | (u32::from(*active) << slot)
                    });
                let lod_sources = self
                    .lod
                    .as_ref()
                    .filter(|_| mask != 0)
                    .map_or(0, |lod| lod.temporal_selected().2);
                let capture_params = [layout.sources, lod_sources, mask, 0];
                let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
                let bindings = TemporalBindingsSnapshot {
                    previous: OwnedBuffer::new(
                        device,
                        "Xor private temporal previous input",
                        plan.leases.input,
                        usage,
                    ),
                    uniform: OwnedBuffer::new(
                        device,
                        "Xor private temporal view uniforms",
                        plan.leases.uniform,
                        wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    ),
                    stride: layout.view_stride,
                    sources: layout.sources,
                };
                let rows = OwnedBuffer::new(
                    device,
                    "Xor immutable temporal candidate",
                    plan.leases.candidate,
                    usage | wgpu::BufferUsages::COPY_SRC,
                );
                let capture = plan.leases.capture.map(|lease| {
                    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Xor immutable temporal capture16 parameters"),
                        size: lease.bytes(),
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: true,
                    });
                    buffer
                        .get_mapped_range_mut(..)
                        .copy_from_slice(bytemuck::bytes_of(&capture_params));
                    buffer.unmap();
                    OwnedBuffer { buffer, lease }
                });
                let (color_snapshot, color) = plan.color.map_or((None, None), |plan| {
                    let (snapshot, candidate) = plan.commit(device);
                    (Some(snapshot), Some(candidate))
                });
                PendingFrame::Motion(Box::new(MotionCandidate {
                    snapshot: TemporalSnapshot {
                        rows,
                        key: plan.key,
                        views: plan.views,
                        color: color_snapshot,
                        skin: self.skin_motion_candidate().map(|h| h.snapshot()),
                    },
                    bindings,
                    staging: Some(plan.staging.commit(device)),
                    capture,
                    layout,
                    lod_sources,
                    capture_params,
                    captured: false,
                    color,
                    skin: self.skin_motion_candidate(),
                }))
            }
        });
    }
    pub(in crate::canvas_wgpu::scene) fn temporal_bindings(
        &self,
    ) -> Option<&TemporalBindingsSnapshot> {
        match self.temporal.pending.as_ref()? {
            PendingFrame::Motion(frame) => Some(&frame.bindings),
            PendingFrame::Gap => None,
        }
    }
}
