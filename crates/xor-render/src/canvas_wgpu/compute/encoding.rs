pub(super) mod copies;
use super::{
    submission::ComputeParticipant, ComputeError as E, ComputeExecutionPlan, ComputeTicket,
};
use crate::{
    canvas_wgpu::{scene::checked_program_creation_async, WgpuCanvasRenderer},
    production::ProductionPass,
};
use std::sync::Arc;
impl WgpuCanvasRenderer {
    /// 纯资格错误在claim前；相同生产图的全部Copy/Compute进共同encoder。
    pub fn encode_compute(
        &mut self,
        frame: &mut xor_gpu::GpuFrameEncoder,
        plan: ComputeExecutionPlan,
    ) -> Result<ComputeTicket, E> {
        crate::canvas_wgpu::async_support::wait_native(self.encode_compute_async(frame, plan))
    }

    /// 异步校验完成后才交付候选；浏览器必须使用本入口。
    pub async fn encode_compute_async(
        &mut self,
        frame: &mut xor_gpu::GpuFrameEncoder,
        plan: ComputeExecutionPlan,
    ) -> Result<ComputeTicket, E> {
        let context = self.gpu_context.as_ref().ok_or(E::ContextMismatch)?;
        if !Arc::ptr_eq(context, frame.context()) {
            return Err(E::ContextMismatch);
        }
        context
            .ensure_available()
            .map_err(|e| E::DeviceLost(e.to_string()))?;
        let Some(owner) = plan.owner else {
            return Ok(ComputeTicket {
                owner: None,
                data: plan.data,
                outputs: plan.outputs,
                texture_outputs: plan.texture_outputs,
            });
        };
        if !Arc::ptr_eq(context, &owner.program.context) {
            return Err(E::ContextMismatch);
        }
        if !self.scene.owns_compute_program(&owner.program._capacity) {
            return Err(E::Invalid("执行计划不是本Renderer账本".into()));
        }
        let layout = owner.graph.compute_layout();
        if layout.buffers.len() != owner.buffers.len()
            || layout.copies.len() != owner.reads.len()
            || layout.textures.len() != owner.images.textures.len()
            || layout.texture_copies.len() != owner.image_reads.len()
            || owner.graph.passes().iter().any(|p| {
                !matches!(
                    p,
                    ProductionPass::AuthorComputeUpload
                        | ProductionPass::AuthorCompute
                        | ProductionPass::AuthorComputeReadback
                )
            })
        {
            return Err(E::Invalid("实际Compute Owner与图不同".into()));
        }
        for ((buffer, upload), resource) in owner
            .buffers
            .iter()
            .zip(&owner.uploads)
            .zip(&layout.buffers)
        {
            let capacity = upload
                .lock()
                .map_err(|_| E::Invalid("私有暂存锁损坏".into()))?
                .capacity();
            if buffer.buffer.size() != buffer.lease.bytes()
                || buffer.lease.bytes() != resource.resource.bytes
                || capacity != resource.upload.bytes
            {
                return Err(E::Invalid("Buffer/预付源/图费用不同".into()));
            }
        }
        for (texture, resource) in owner.images.textures.iter().zip(&layout.textures) {
            if texture.lease.bytes() != resource.resource.bytes {
                return Err(E::Invalid("Texture真实费用与图不同".into()));
            }
        }
        if plan
            .outputs
            .iter()
            .zip(&owner.reads)
            .any(|(out, r)| out.slot != owner.buffers[r.buffer_index].slot)
        {
            return Err(E::Invalid("读回目录指向错误Owner".into()));
        }
        frame
            .check_participant(&owner)
            .map_err(|e| E::Invalid(e.to_string()))?;
        let slot = frame
            .claim_participant(&owner)
            .map_err(|e| E::Invalid(e.to_string()))?;
        checked_program_creation_async(context.device(), "author Compute encoding", || {
            for pass in owner.graph.passes() {
                match pass {
                    ProductionPass::AuthorComputeUpload => {
                        copies::buffers(frame.encoder_mut(), &owner.buffers, &owner.uploads);
                        for upload in &owner.images.uploads {
                            upload
                                .staging
                                .lock()
                                .expect("私有图像暂存锁")
                                .copy_to_texture(
                                    frame.encoder_mut(),
                                    &owner.images.textures[upload.texture].texture,
                                    upload.mip,
                                    upload.extent,
                                    upload.pitch,
                                );
                        }
                    }
                    ProductionPass::AuthorCompute => {
                        let mut pass =
                            frame
                                .encoder_mut()
                                .begin_compute_pass(&wgpu::ComputePassDescriptor {
                                    label: Some("Xor author Compute"),
                                    timestamp_writes: None,
                                });
                        pass.set_pipeline(&owner.program.pipeline);
                        for (index, b) in owner.bindings.iter().enumerate() {
                            pass.set_bind_group(index as u32, Some(b), &[]);
                        }
                        pass.dispatch_workgroups(
                            owner.workgroups[0],
                            owner.workgroups[1],
                            owner.workgroups[2],
                        );
                    }
                    ProductionPass::AuthorComputeReadback => {
                        let target = owner.staging.as_ref().expect("图含读回时已预付staging");
                        for r in &owner.reads {
                            let source = &owner.buffers[r.buffer_index];
                            assert!(r.offset + r.size <= source.logical_size);
                            frame.encoder_mut().copy_buffer_to_buffer(
                                &source.buffer,
                                r.offset,
                                target,
                                r.staging_offset,
                                r.size,
                            );
                        }
                        copies::textures(frame.encoder_mut(), target, &owner.image_reads, |i| {
                            &owner.images.textures[i].texture
                        });
                    }
                    _ => unreachable!("前置已核Compute-only生产图"),
                }
            }
        })
        .await?;
        context
            .ensure_available()
            .map_err(crate::canvas_wgpu::CanvasRenderError::GpuDeviceLost)?;
        slot.install(Box::new(ComputeParticipant {
            owner: owner.clone(),
        }));
        Ok(ComputeTicket {
            owner: Some(owner),
            data: plan.data,
            outputs: plan.outputs,
            texture_outputs: plan.texture_outputs,
        })
    }
}
