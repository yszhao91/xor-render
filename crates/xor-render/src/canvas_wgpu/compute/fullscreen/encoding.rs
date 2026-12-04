use super::super::{
    encoding::copies, submission::ExecutionParticipant, ComputeError as E, ComputeTicket,
};
use super::{draws, owner::FullscreenExecutionPlan};
use crate::{
    canvas_wgpu::{scene::checked_program_creation_async, WgpuCanvasRenderer},
    production::FullscreenGraphStep,
};
use std::sync::Arc;
impl WgpuCanvasRenderer {
    /// 一次共同帧中按真实图依次编码各RenderPass，资源直到GPU完成仍由原Owner保活。
    pub fn encode_graphics_sequence(
        &mut self,
        frame: &mut xor_gpu::GpuFrameEncoder,
        plan: FullscreenExecutionPlan,
    ) -> Result<ComputeTicket, E> {
        crate::canvas_wgpu::async_support::wait_native(
            self.encode_graphics_sequence_async(frame, plan),
        )
    }

    /// 异步校验完成后才交付候选；浏览器必须使用本入口。
    pub async fn encode_graphics_sequence_async(
        &mut self,
        frame: &mut xor_gpu::GpuFrameEncoder,
        plan: FullscreenExecutionPlan,
    ) -> Result<ComputeTicket, E> {
        let context = self.gpu_context.as_ref().ok_or(E::ContextMismatch)?;
        let owner = plan.owner;
        if !Arc::ptr_eq(context, frame.context()) || !Arc::ptr_eq(context, &owner.context) {
            return Err(E::ContextMismatch);
        }
        context
            .ensure_available()
            .map_err(|e| E::DeviceLost(e.to_string()))?;
        for pass in &owner.programs {
            if !self.scene.owns_compute_program(&pass.program._capacity) {
                return Err(E::Invalid("Fullscreen执行不是本Renderer原账本".into()));
            }
        }
        let layout = owner.graph.fullscreen_layout();
        if layout.steps.len() != owner.graph.passes().len()
            || layout
                .steps
                .iter()
                .zip(owner.graph.passes())
                .any(|(step, pass)| step.production_pass() != *pass)
            || owner.programs.iter().enumerate().any(|(index, pass)| {
                layout
                    .steps
                    .iter()
                    .filter(|step| **step == FullscreenGraphStep::Draw(index as u8))
                    .count()
                    != 1
                    || layout
                        .textures
                        .get(pass.target)
                        .is_none_or(|target| layout.targets.get(index) != Some(&target.id))
                    || layout.depths.get(index).copied().flatten()
                        != pass.depth.map(|i| layout.textures[i].id)
            })
            || layout.textures.len() != owner.targets.len()
            || layout.buffers.len() != owner.buffers.len()
            || owner.programs.len() != layout.targets.len()
            || owner
                .targets
                .iter()
                .zip(&layout.textures)
                .any(|(a, b)| a.lease().bytes() != b.bytes)
        {
            return Err(E::Invalid("Fullscreen Owner与已准入图不同".into()));
        }
        frame
            .check_participant(&owner)
            .map_err(|e| E::Invalid(e.to_string()))?;
        let slot = frame
            .claim_participant(&owner)
            .map_err(|e| E::Invalid(e.to_string()))?;
        checked_program_creation_async(context.device(), "author Fullscreen encoding", || {
            for p in &layout.steps {
                match *p {
                    FullscreenGraphStep::Upload => {
                        copies::buffers(frame.encoder_mut(), &owner.buffers, &owner.uploads)
                    }
                    FullscreenGraphStep::Draw(index) => {
                        let p = &owner.programs[index as usize];
                        let target = &owner.targets[p.target];
                        let key = target.key();
                        let mut pass =
                            frame
                                .encoder_mut()
                                .begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: Some("Xor author fullscreen pass"),
                                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                        view: target.view(),
                                        depth_slice: None,
                                        resolve_target: None,
                                        ops: wgpu::Operations {
                                            load: wgpu::LoadOp::Clear(p.clear),
                                            store: wgpu::StoreOp::Store,
                                        },
                                    })],
                                    depth_stencil_attachment: p.depth.map(|i| {
                                        wgpu::RenderPassDepthStencilAttachment {
                                            view: owner.targets[i].view(),
                                            depth_ops: Some(wgpu::Operations {
                                                load: wgpu::LoadOp::Clear(
                                                    p.depth_clear.expect("已核Depth32Float clear"),
                                                ),
                                                store: wgpu::StoreOp::Store,
                                            }),
                                            stencil_ops: None,
                                        }
                                    }),
                                    timestamp_writes: None,
                                    occlusion_query_set: None,
                                    multiview_mask: None,
                                });
                        pass.set_pipeline(&p.program.pipeline);
                        for (i, b) in p.bindings.iter().enumerate() {
                            pass.set_bind_group(i as u32, Some(b), &[])
                        }
                        pass.set_viewport(
                            0.,
                            0.,
                            key.extent[0] as f32,
                            key.extent[1] as f32,
                            0.,
                            1.,
                        );
                        pass.set_scissor_rect(
                            p.scissor[0],
                            p.scissor[1],
                            p.scissor[2],
                            p.scissor[3],
                        );
                        draws::encode(&mut pass, &p.draws, &owner.buffers);
                    }
                    FullscreenGraphStep::Readback => copies::textures(
                        frame.encoder_mut(),
                        owner.staging.as_ref().expect("图含读回时已预付"),
                        &owner.image_reads,
                        |i| owner.targets[i].texture(),
                    ),
                }
            }
        })
        .await?;
        context
            .ensure_available()
            .map_err(crate::canvas_wgpu::CanvasRenderError::GpuDeviceLost)?;
        slot.install(Box::new(ExecutionParticipant {
            owner: owner.clone(),
        }));
        Ok(ComputeTicket {
            owner: Some(owner),
            data: plan.data,
            outputs: plan.outputs,
            texture_outputs: plan.texture_outputs,
        })
    }
    /// 旧全屏接口沿共同图形encode，无第二帧/参与者/提交器。
    pub fn encode_fullscreen_sequence(
        &mut self,
        frame: &mut xor_gpu::GpuFrameEncoder,
        plan: FullscreenExecutionPlan,
    ) -> Result<ComputeTicket, E> {
        crate::canvas_wgpu::async_support::wait_native(
            self.encode_fullscreen_sequence_async(frame, plan),
        )
    }

    /// 异步校验完成后才交付候选；浏览器必须使用本入口。
    pub async fn encode_fullscreen_sequence_async(
        &mut self,
        frame: &mut xor_gpu::GpuFrameEncoder,
        plan: FullscreenExecutionPlan,
    ) -> Result<ComputeTicket, E> {
        self.encode_graphics_sequence_async(frame, plan).await
    }
}
