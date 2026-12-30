//! 外部宿主合同与整帧分派；所有输入仍借用原始快照。
use super::SceneFrame;
use crate::{
    canvas::RenderCanvasRequest,
    canvas_wgpu::{scene::elapsed_ns, CanvasRenderError, WgpuCanvasRenderer, WgpuCanvasTarget},
};
use web_time::Instant;

impl WgpuCanvasRenderer {
    /// 将当前场景编码到宿主帧；同一renderer的命令须按编码顺序提交到同一队列。
    /// 允许延迟提交和丢弃；后续帧重放未完成上传，预算不足时由宿主重试。
    pub fn render(
        &mut self,
        target: WgpuCanvasTarget<'_>,
        requests: &[RenderCanvasRequest],
    ) -> Result<(), CanvasRenderError> {
        if self.gpu_context.is_some() {
            return Err(CanvasRenderError::GpuContextRequired);
        }
        let result = self.render_internal(target, requests, None);
        self.record_texture_residency_result(&result);
        result
    }

    /// 使用真实宿主设备域编码；encoder和附件须来自同一可信宿主帧出口。
    /// 先验域再变更状态，并仅使用context实际Device/Queue，不信任裸设备配对。
    pub fn render_with_context<'a>(
        &mut self,
        context: &'a std::sync::Arc<xor_gpu::GpuContext>,
        mut target: WgpuCanvasTarget<'a>,
        requests: &[RenderCanvasRequest],
    ) -> Result<(), CanvasRenderError> {
        if !self
            .gpu_context
            .as_ref()
            .is_some_and(|owner| std::sync::Arc::ptr_eq(owner, context))
        {
            return Err(CanvasRenderError::GpuContextMismatch);
        }
        target.device = context.device();
        target.queue = context.queue();
        let result = self.render_internal(target, requests, None);
        self.record_texture_residency_result(&result);
        result
    }

    pub(super) fn render_internal(
        &mut self,
        target: WgpuCanvasTarget<'_>,
        requests: &[RenderCanvasRequest],
        consumer: Option<&mut dyn crate::canvas_wgpu::WgpuCanvasOutputConsumer>,
    ) -> Result<(), CanvasRenderError> {
        if !self.scene_snapshot.particle_emitters.is_empty() {
            return Err(CanvasRenderError::TrackedGpuFrameRequired);
        }
        if requests
            .iter()
            .any(|request| request.auxiliary_outputs.motion_vectors)
        {
            return Err(CanvasRenderError::TrackedGpuFrameRequired);
        }
        if target.format != self.format {
            return Err(CanvasRenderError::FormatMismatch);
        }
        if target.sample_count != self.sample_count {
            return Err(CanvasRenderError::SampleCountMismatch);
        }
        let views = super::super::views::FrameViewsPlan::plan_for_effects(
            requests,
            [target.width, target.height],
            &self.camera,
            super::layers::cull_mask(&self.scene_snapshot),
            self.scene.effect_config(),
            self.temporal_sample_ordinal,
        )?
        .with_editor_display(self.interaction_highlights, self.guides.grid_active())
        .with_scene_post_depth(
            self.scene_snapshot
                .environment
                .post_process_material
                .is_some(),
        );
        if views.has_temporal_aa_views() {
            return Err(CanvasRenderError::TrackedGpuFrameRequired);
        }
        self.render_planned(target, &views, consumer, false, false)
    }

    /// 所有入口共享同次纯视图计划，不复制另一份相机或第二套场景权威。
    pub(super) fn render_planned(
        &mut self,
        target: WgpuCanvasTarget<'_>,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
        consumer: Option<&mut dyn crate::canvas_wgpu::WgpuCanvasOutputConsumer>,
        tracked: bool,
        vertex_storage: bool,
    ) -> Result<(), CanvasRenderError> {
        super::super::async_support::wait_native(self.render_planned_async(
            target,
            views,
            consumer,
            tracked,
            vertex_storage,
            None,
        ))
    }

    pub(super) async fn render_planned_async(
        &mut self,
        mut target: WgpuCanvasTarget<'_>,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
        consumer: Option<&mut dyn crate::canvas_wgpu::WgpuCanvasOutputConsumer>,
        tracked: bool,
        vertex_storage: bool,
        upload_ticket: Option<crate::canvas_wgpu::uploads::UploadTicket>,
    ) -> Result<(), CanvasRenderError> {
        // 不支持的显式距离策略在环境回收、上传池和附件创建之前拒绝。
        self.scene.validate_visibility_distance(views)?;
        if let Some(keys) = self
            .scene_snapshot
            .environment
            .active_moon_textures()
            .filter(|keys| self.assets_dirty || !self.scene.same_moon_keys(keys))
        {
            keys.validate_sources(&self.asset_snapshot)
                .map_err(
                    |(key, reason)| CanvasRenderError::InvalidTextureMipProvenance {
                        texture_key: key.into(),
                        reason: reason.into(),
                    },
                )?;
        }
        self.scene
            .validate_motion_admission(target.device, views, vertex_storage)?;
        self.refresh_local_lightmap_source(views.has_renderable_views())?;
        // 输入纯预检完成后才回收实际环境owner；callback只发布完成事实。
        self.scene.collect_completed_environment();
        self.scene.begin_cpu_preparation();
        let started = Instant::now();
        let mut uploads = self.upload_pool.begin(target.device)?;
        if let Some(ticket) = upload_ticket {
            uploads.track_submission(ticket);
        }
        // begin先回收实际完成journal；完整候选才驱动原质量事务重新绑定。
        if self.scene.texture_streaming_promotion_ready() {
            self.texture_residency_dirty = true;
            self.scene.note_shadow_texture_promotion();
        }
        self.scene.begin_shadow_cache_frame(
            tracked,
            views.has_renderable_views(),
            crate::canvas_wgpu::scene::ShadowCacheFrame {
                scene_revision: self.scene_revision,
                asset_revision: self.shadow_asset_revision,
                texture_revision: self.shadow_texture_revision,
                texture_residency_revision: 0,
                world_origin: self.world_frame.origin().map(f64::to_bits),
                textures_stable: !self.texture_residency_dirty
                    && !self.scene.texture_streaming_pending(),
            },
        );
        // 先核同一材质根/域，CAD或空视口也不能吞非法引用；GPU程序只在真实3D需求时创建。
        let post_source = self
            .scene_snapshot
            .environment
            .post_process_material
            .as_deref()
            .map(|key| self.asset_snapshot.post_process_material(key))
            .transpose()
            .map_err(|reason| CanvasRenderError::ProgramPreparationFailed {
                stage: "ScenePost材质根",
                reason,
            })?;
        let post_plan = self
            .scene
            .plan_author_post(
                self.gpu_context.clone(),
                post_source,
                views,
                [target.width, target.height],
            )
            .await?;
        let target_plan = self.scene.plan_frame_targets_for_views(
            target.device,
            views,
            [target.width, target.height],
        )?;
        self.scene.preparation_mut().upload_pool_begin_cpu_ns = elapsed_ns(started);
        let cloud_volume = self.scene.plan_cloud_volume(
            target.device,
            &self.scene_snapshot.environment,
            &self.asset_snapshot,
            views,
            self.shadow_texture_revision,
        )?;
        let shelter = self.scene.plan_shelter(
            target.device,
            &self.scene_snapshot.environment,
            views,
            self.world_frame,
        )?;
        let mut frame = SceneFrame {
            source_context: self.gpu_context.as_deref(),
            shelter,
            cloud_volume,
            renderer: &mut self.scene,
            assets: &self.asset_snapshot,
            snapshot: &self.scene_snapshot,
            gizmo_mode: self.gizmo_mode,
            display_style: self.display_style,
            scene_dirty: &mut self.scene_dirty,
            lighting_dirty: &mut self.lighting_dirty,
            temporal_shading_dirty: &mut self.temporal_shading_dirty,
            assets_dirty: &mut self.assets_dirty,
            texture_residency_dirty: &mut self.texture_residency_dirty,
            environment_source_dirty: &mut self.environment_source_dirty,
            environment_params_dirty: &mut self.environment_params_dirty,
            pending_instances: &mut self.pending_instances,
            world_frame: self.world_frame,
            temporal_vertex_storage: vertex_storage,
            lightmap_source: self.lightmap_source.proof,
            simulation_time_seconds: self.simulation_time_seconds,
        };
        if uploads.scene_rebuild_required {
            super::recovery::encode(
                &mut frame,
                &mut target,
                &mut uploads,
                views,
                target_plan,
                post_plan,
            )
            .await
        } else {
            super::normal::encode(
                &mut frame,
                &mut target,
                &mut uploads,
                views,
                target_plan,
                post_plan,
            )
            .await
        }?;
        self.encode_guides(&mut target, views);
        // 已成功编码的同encoder中消费；原上传完成守卫也保护这些附件后续读命令。
        if let Some(consumer) = consumer {
            let outputs = self.scene.borrow_surface_outputs(
                views,
                self.scene_revision,
                self.world_frame,
                consumer.needs_view_metadata(),
            );
            let (graph, config) = self.scene.capture_graph_source();
            consumer.bind_frame_graph(graph, config);
            consumer.encode(target.device, target.encoder, &outputs);
        }
        if !tracked && views.has_renderable_views() {
            // 裸队列缺实际提交回执，保守隔断历史；不将编码候选晋升为上一帧。
            self.scene.invalidate_untracked_history();
        }
        Ok(())
    }
}
