use super::super::{
    images,
    plan::{readback, resources},
    ComputeError as E,
};
use super::{
    graph,
    owner::{
        FullscreenExecutionPlan, FullscreenOwner, Pass, PreparedFullscreenProgram,
        PreparedGraphicsProgram,
    },
    shape, FullscreenSequenceRequest, GraphicsSequenceRequest,
};
use crate::canvas_wgpu::{
    scene::{
        checked_program_creation_async,
        targets::{AttachmentKey, AttachmentRequest, AttachmentRole},
    },
    uploads::DeferredStagingPlan,
    WgpuCanvasRenderer,
};
use std::sync::{atomic::AtomicU64, Arc};
impl WgpuCanvasRenderer {
    /// 计划请求只借源bytes；返回前已移入原预付staging，plan/Ticket不借CLI内存。
    pub fn plan_fullscreen_sequence(
        &mut self,
        programs: &[PreparedFullscreenProgram],
        r: &FullscreenSequenceRequest<'_>,
    ) -> Result<FullscreenExecutionPlan, E> {
        crate::canvas_wgpu::async_support::wait_native(
            self.plan_fullscreen_sequence_async(programs, r),
        )
    }

    /// 异步校验完成后才交付候选；浏览器必须使用本入口。
    pub async fn plan_fullscreen_sequence_async(
        &mut self,
        programs: &[PreparedFullscreenProgram],
        r: &FullscreenSequenceRequest<'_>,
    ) -> Result<FullscreenExecutionPlan, E> {
        self.plan_graphics_inner(
            programs,
            &r.graphics(),
            #[cfg(test)]
            None,
        )
        .await
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu::compute) fn test_plan_fullscreen_pending_fault(
        &mut self,
        programs: &[PreparedFullscreenProgram],
        r: &FullscreenSequenceRequest<'_>,
        witness: &mut Option<super::test_access::PendingProbe>,
    ) -> Result<FullscreenExecutionPlan, E> {
        crate::canvas_wgpu::async_support::wait_native(self.plan_graphics_inner(
            programs,
            &r.graphics(),
            Some(witness),
        ))
    }
    /// 真VB/IB与旧Fullscreen只走这一份Owner/预算/原图事务。
    pub fn plan_graphics_sequence(
        &mut self,
        programs: &[PreparedGraphicsProgram],
        r: &GraphicsSequenceRequest<'_>,
    ) -> Result<FullscreenExecutionPlan, E> {
        crate::canvas_wgpu::async_support::wait_native(
            self.plan_graphics_sequence_async(programs, r),
        )
    }

    /// 异步校验完成后才交付候选；浏览器必须使用本入口。
    pub async fn plan_graphics_sequence_async(
        &mut self,
        programs: &[PreparedGraphicsProgram],
        r: &GraphicsSequenceRequest<'_>,
    ) -> Result<FullscreenExecutionPlan, E> {
        self.plan_graphics_inner(
            programs,
            r,
            #[cfg(test)]
            None,
        )
        .await
    }
    async fn plan_graphics_inner(
        &mut self,
        programs: &[PreparedGraphicsProgram],
        r: &GraphicsSequenceRequest<'_>,
        #[cfg(test)] fault: Option<&mut Option<super::test_access::PendingProbe>>,
    ) -> Result<FullscreenExecutionPlan, E> {
        let context = self.gpu_context.as_ref().ok_or(E::ContextMismatch)?.clone();
        context
            .ensure_available()
            .map_err(|e| E::DeviceLost(e.to_string()))?;
        for p in programs {
            if !Arc::ptr_eq(&context, &p.owner.context) {
                return Err(E::ContextMismatch);
            }
            if !self.scene.owns_compute_program(&p.owner._capacity) {
                return Err(E::Invalid(
                    "Fullscreen Prepared不属本Renderer原计数账本".into(),
                ));
            }
        }
        let shape = shape::validate(programs, r, &context)?;
        let mut gpu = self
            .scene
            .compute_resource_budget()
            .reserve(shape.resource.buffer_bytes)?;
        let mut leases = Vec::new();
        let mut uploads: Vec<DeferredStagingPlan> = Vec::new();
        for b in &shape.resource.buffers {
            leases.push(gpu.lease(b.physical)?);
            uploads.push(self.upload_pool.plan_deferred(b.physical)?);
        }
        let readback = readback::reserve(&self.scene.capture_resource_budget(), &shape.resource)?;
        let mut requests = Vec::new();
        for (i, t) in shape.resource.images.textures.iter().enumerate() {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC;
            if !t.features.allowed_usages.contains(usage) {
                return Err(E::Unsupported("实际格式缺附件/采样/读回usage".into()));
            }
            requests.push(AttachmentRequest {
                role: AttachmentRole::Author(i as u16),
                key: AttachmentKey::d2([t.extent[0], t.extent[1]], t.format.gpu(), 1, usage),
                label: "Xor author fullscreen attachment",
                immutable_zero: false,
            });
        }
        for (i, p) in programs.iter().enumerate() {
            if p.owner.depth.is_some() {
                let extent = shape.resource.images.textures[0].extent;
                requests.push(AttachmentRequest {
                    role: AttachmentRole::AuthorDepth(i as u16),
                    key: AttachmentKey::d2(
                        [extent[0], extent[1]],
                        wgpu::TextureFormat::Depth32Float,
                        1,
                        wgpu::TextureUsages::RENDER_ATTACHMENT,
                    ),
                    label: "Xor author graphics depth",
                    immutable_zero: false,
                });
            }
        }
        let admitted = self.scene.plan_author_targets(requests)?;
        let graph = graph::compile(
            &shape,
            &leases,
            &uploads,
            &admitted,
            readback.staging_lease.as_ref(),
        )?;
        let device = context.device();
        let created = checked_program_creation_async(device, "author Fullscreen resources", || {
            let pending = admitted.create_pending(device);
            #[cfg(test)]
            if let Some(witness) = fault {
                *witness = Some(super::test_access::pending(&pending));
                crate::canvas_wgpu::scene::SceneRenderer::test_author_validation_fault(device);
            }
            let targets = shape
                .attachment_roles
                .iter()
                .map(|role| pending.get(*role).unwrap().clone())
                .collect::<Vec<_>>();
            let (buffers, uploads) = resources::create_buffers(
                device,
                &shape.resource.buffers,
                r.resources,
                leases,
                uploads,
                || {},
            );
            let samplers = shape
                .resource
                .images
                .samplers
                .iter()
                .map(|i| images::create_sampler(device, &r.resources.samplers[*i]))
                .collect::<Vec<_>>();
            let mut passes = Vec::new();
            let mut all_views = Vec::new();
            for (i, program) in programs.iter().enumerate() {
                let views = shape::views(&shape.bindings[i], &targets);
                let bindings = resources::create_groups(
                    device,
                    &program.owner.layouts,
                    &shape.bindings[i],
                    &buffers,
                    &views,
                    &samplers,
                );
                all_views.extend(views);
                let c = shape.clears[i];
                passes.push(Pass {
                    program: program.owner.clone(),
                    bindings,
                    target: shape.targets[i],
                    scissor: shape.scissors[i],
                    depth: shape.depths[i],
                    depth_clear: shape.depth_clears[i],
                    draws: shape.draws[i].clone(),
                    clear: wgpu::Color {
                        r: c[0],
                        g: c[1],
                        b: c[2],
                        a: c[3],
                    },
                });
            }
            let staging = resources::create_staging(device, readback.staging_lease.as_ref(), || {});
            (
                pending, targets, buffers, uploads, samplers, passes, all_views, staging,
            )
        })
        .await?;
        context
            .ensure_available()
            .map_err(crate::canvas_wgpu::CanvasRenderError::GpuDeviceLost)?;
        let (pending, targets, buffers, uploads, samplers, passes, views, staging) = created;
        self.scene.commit_author_targets(pending);
        Ok(FullscreenExecutionPlan {
            owner: Arc::new(FullscreenOwner {
                context,
                programs: passes,
                targets,
                buffers,
                uploads,
                _views: views,
                _samplers: samplers,
                image_reads: shape.resource.image_reads,
                staging,
                cpu_lease: readback.cpu_lease,
                extra_cpu_lease: readback.extra_cpu_lease,
                _staging_lease: readback.staging_lease,
                graph,
                submitted: AtomicU64::new(0),
            }),
            data: readback.data,
            outputs: readback.outputs,
            texture_outputs: readback.texture_outputs,
        })
    }
}
