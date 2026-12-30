//! 原生产renderer与共同宿主帧接线；回执发布只由xor-gpu唯一提交边界负责。
use crate::{
    canvas::RenderCanvasRequest,
    canvas_wgpu::{
        views::FrameViewsPlan, CanvasRenderError, WgpuCanvasAttachments, WgpuCanvasOutputConsumer,
        WgpuCanvasRenderer, WgpuCanvasTarget,
    },
};
use std::sync::Arc;
use xor_gpu::GpuFrameEncoder;

impl WgpuCanvasRenderer {
    /// 将原Canvas场景编码到同Context共同帧；宿主成功submit后才发布上一帧状态。
    /// 同renderer帧仍按编码顺序提交，取消整帧不晋升candidate。
    pub fn render_frame(
        &mut self,
        frame: &mut GpuFrameEncoder,
        attachments: WgpuCanvasAttachments<'_>,
        requests: &[RenderCanvasRequest],
    ) -> Result<(), CanvasRenderError> {
        let result = super::super::async_support::wait_native(self.render_tracked(
            frame,
            attachments,
            requests,
            None,
        ));
        self.record_texture_residency_result(&result);
        result
    }

    /// 在原共同encoder中立即消费本帧AOV；跨帧保留须由consumer复制独立资源。
    pub fn render_frame_with_outputs(
        &mut self,
        frame: &mut GpuFrameEncoder,
        attachments: WgpuCanvasAttachments<'_>,
        requests: &[RenderCanvasRequest],
        consumer: &mut dyn WgpuCanvasOutputConsumer,
    ) -> Result<(), CanvasRenderError> {
        let result = super::super::async_support::wait_native(self.render_tracked(
            frame,
            attachments,
            requests,
            Some(consumer),
        ));
        self.record_texture_residency_result(&result);
        result
    }

    /// 共享帧异步编码；GPU 校验成功后才发布程序，调用者随后提交同一帧。
    /// 等待期间独占渲染器和帧，取消 Future 时必须丢弃整个帧，不能提交部分命令。
    pub async fn render_frame_async(
        &mut self,
        frame: &mut GpuFrameEncoder,
        attachments: WgpuCanvasAttachments<'_>,
        requests: &[RenderCanvasRequest],
    ) -> Result<(), CanvasRenderError> {
        let result = self
            .render_tracked(frame, attachments, requests, None)
            .await;
        self.record_texture_residency_result(&result);
        result
    }

    async fn render_tracked(
        &mut self,
        frame: &mut GpuFrameEncoder,
        attachments: WgpuCanvasAttachments<'_>,
        requests: &[RenderCanvasRequest],
        consumer: Option<&mut dyn WgpuCanvasOutputConsumer>,
    ) -> Result<(), CanvasRenderError> {
        let context = Arc::clone(frame.context());
        if !self
            .gpu_context
            .as_ref()
            .is_some_and(|owner| Arc::ptr_eq(owner, &context))
        {
            return Err(CanvasRenderError::GpuContextMismatch);
        }
        context
            .ensure_available()
            .map_err(CanvasRenderError::GpuDeviceLost)?;
        if attachments.format != self.format {
            return Err(CanvasRenderError::FormatMismatch);
        }
        if attachments.sample_count != self.sample_count {
            return Err(CanvasRenderError::SampleCountMismatch);
        }
        let views = FrameViewsPlan::plan_for_effects(
            requests,
            [attachments.width, attachments.height],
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
        let views = views.with_particle_depth(
            &self.scene_snapshot.particle_emitters,
            requests,
            [attachments.width, attachments.height],
        )?;
        if !self.scene_snapshot.particle_emitters.is_empty() && views.has_renderable_views() {
            let flags = context.downlevel_capabilities().flags;
            if !flags.contains(
                wgpu::DownlevelFlags::VERTEX_STORAGE | wgpu::DownlevelFlags::INDIRECT_EXECUTION,
            ) {
                return Err(CanvasRenderError::InvalidParticleEmitter {
                    emitter_id: String::new(),
                    reason: "粒子需要实际Vertex Storage与Indirect执行许可".into(),
                });
            }
        }
        // 先拒绝重复 owner；CPU 几何仍可能 Pending，此时不能留下未安装槽。
        // NoRender不注册order/history，也不改变实际提交帧的last_submitted。
        let owner = views
            .has_renderable_views()
            .then(|| self.scene.temporal_owner());
        let shadow_cache_owner = views
            .has_renderable_views()
            .then(|| self.scene.shadow_cache_owner());
        if let Some(owner) = &owner {
            frame.check_participant(owner).map_err(|error| {
                CanvasRenderError::GpuFrameRegistrationFailed {
                    reason: error.to_string(),
                }
            })?;
        }
        if let Some(owner) = &shadow_cache_owner {
            frame.check_participant(owner).map_err(|error| {
                CanvasRenderError::GpuFrameRegistrationFailed {
                    reason: error.to_string(),
                }
            })?;
        }
        let vertex_storage = context
            .downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::VERTEX_STORAGE);
        let target = WgpuCanvasTarget {
            device: context.device(),
            queue: context.queue(),
            encoder: frame.encoder_mut(),
            color_view: attachments.color_view,
            resolve_target: attachments.resolve_target,
            format: attachments.format,
            width: attachments.width,
            height: attachments.height,
            sample_count: attachments.sample_count,
        };
        // 与已经过 Context 检查的历史参与者绑定。准备中、无视口或丢弃均无提交证明。
        let ticket = owner
            .as_ref()
            .map(|_| crate::canvas_wgpu::uploads::UploadTicket::default());
        let result = self
            .render_planned_async(
                target,
                &views,
                consumer,
                true,
                vertex_storage,
                ticket.clone(),
            )
            .await;
        // Pending 只从完整 CPU 几何计划、Canvas commit 编码之前返回。
        // 宿主会继续提交 UI 等待帧，不能将不存在的 Canvas 登记为参与者。
        if matches!(result, Err(CanvasRenderError::ScenePreparationPending)) {
            return result;
        }
        let slot = owner
            .map(|owner| frame.claim_participant(&owner))
            .transpose()
            .map_err(|error| CanvasRenderError::GpuFrameRegistrationFailed {
                reason: error.to_string(),
            })?;
        let shadow_cache_slot = shadow_cache_owner
            .as_ref()
            .map(|owner| frame.claim_participant(owner))
            .transpose()
            .map_err(|error| CanvasRenderError::GpuFrameRegistrationFailed {
                reason: error.to_string(),
            })?;
        // 真正失败仍通过未安装槽取消整帧；不能让忽略错误的宿主提交半个 Canvas。
        result?;
        if views.has_temporal_aa_views() {
            self.temporal_sample_ordinal = self.temporal_sample_ordinal.wrapping_add(1);
        }
        if let Some(slot) = slot {
            let participant = self
                .scene
                .take_temporal_participant(
                    context,
                    slot.ordinal(),
                    ticket.expect("真实视口独占上传票据"),
                )
                .expect("真实Render必须已准入motion或轻量history gap参与者");
            slot.install(participant);
        }
        if let Some(slot) = shadow_cache_slot {
            let participant = self
                .scene
                .take_shadow_cache_participant()
                .expect("可追踪实际Render必须为阴影缓存安装提交候选");
            slot.install(participant);
        }
        Ok(())
    }
}
