//! prepare只消费私有预付资源；所有renderer prepare成功后的submitted才发布历史。
use super::{
    abi::MotionViewUniform,
    snapshot::{MotionCandidate, PendingFrame, SubmittedSnapshot, TemporalSubmittedState},
    view_key::previous_view,
};
use std::sync::{atomic::Ordering, Arc};
use xor_gpu::{GpuContext, GpuFrameParticipant, GpuFrameSubmission, GpuFrameSubmitError};

pub(super) struct TemporalParticipant {
    pub upload_ticket: crate::canvas_wgpu::uploads::UploadTicket,
    pub owner: Arc<TemporalSubmittedState>,
    pub context: Arc<GpuContext>,
    pub claim: u64,
    pub frame: Option<PendingFrame>,
    pub prepared: bool,
    pub wind: Option<super::super::wind::ownership::WindCandidate>,
    pub particles_ready: Option<super::super::particles::ParticleSubmission>,
    pub skin_ready: Option<super::super::skinning::history::SkinSnapshot>,
}
impl GpuFrameParticipant for TemporalParticipant {
    fn prepare(
        &mut self,
        context: &Arc<GpuContext>,
        prelude: &mut wgpu::CommandEncoder,
    ) -> Result<(), GpuFrameSubmitError> {
        if !Arc::ptr_eq(context, &self.context) {
            return Err(GpuFrameSubmitError::ContextMismatch);
        }
        if self.prepared {
            return Err(GpuFrameSubmitError::Preparation(
                "运动历史参与者不能重复prepare".into(),
            ));
        }
        #[cfg(test)]
        if self.owner.fail_next_prepare.swap(false, Ordering::AcqRel) {
            return Err(GpuFrameSubmitError::Preparation(
                "合同注入一次Temporal prepare失败".into(),
            ));
        }
        let previous = {
            let last = self
                .owner
                .last
                .lock()
                .map_err(|_| GpuFrameSubmitError::StatePoisoned)?;
            if let Some(last) = last.as_ref() {
                debug_assert!(last.sequence > 0, "baseline只能来自真实提交回执");
                if last.claim >= self.claim {
                    return Err(GpuFrameSubmitError::ParticipantAlreadySubmitted {
                        claim: self.claim,
                        last_submitted: last.claim,
                    });
                }
            }
            last.as_ref().map(|last| last.snapshot.clone())
        };
        if let Some(PendingFrame::Motion(candidate)) = self.frame.as_mut() {
            if !candidate.captured {
                return Err(GpuFrameSubmitError::Preparation(
                    "当前运动候选未编码实际GPU capture".into(),
                ));
            }
            if candidate
                .color
                .as_ref()
                .is_some_and(|color| !color.resolved.load(Ordering::Acquire) || !color.copied)
            {
                return Err(GpuFrameSubmitError::Preparation(
                    "TAA实际颜色resolve和深度/身份捕获尚未完整编码".into(),
                ));
            }
            let current_raw = self.owner.raw_epoch.load(Ordering::Acquire);
            let compatible = current_raw == candidate.snapshot.key.raw_epoch
                && !self.owner.raw_exhausted.load(Ordering::Acquire);
            let previous = previous.filter(|_| compatible);
            prepare_motion(candidate, previous.clone(), prelude);
            super::color::prepare_color(candidate, previous, prelude);
        }
        if self.skin_ready.as_ref().is_some_and(|skin| !skin.encoded()) {
            return Err(GpuFrameSubmitError::Preparation(
                "动态顶点尚未编码实际Compute".into(),
            ));
        }
        if let Some(wind) = self.wind.as_mut() {
            let previous = self
                .owner
                .wind_last
                .lock()
                .map_err(|_| GpuFrameSubmitError::StatePoisoned)?;
            wind.prepare(previous.as_ref(), prelude);
        }
        if let Some(particles) = self.particles_ready.as_mut() {
            particles.prepare(self.claim, prelude)?;
        }
        self.prepared = true;
        Ok(())
    }
    fn submitted(mut self: Box<Self>, receipt: &GpuFrameSubmission) {
        assert!(self.prepared && Arc::ptr_eq(receipt.context(), &self.context));
        self.upload_ticket.submitted(receipt);
        if let Some(particles) = self.particles_ready.take() {
            particles.submitted(receipt, self.claim);
        }
        if let Some(skin) = &self.skin_ready {
            skin.submitted();
        }
        *self
            .owner
            .wind_last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            self.wind.take().map(|c| c.snapshot);
        let next = match self.frame.take().expect("参与者一次移交") {
            PendingFrame::Gap => None,
            PendingFrame::Motion(candidate) => Some(SubmittedSnapshot {
                snapshot: Arc::new(candidate.snapshot),
                sequence: receipt.sequence(),
                claim: self.claim,
            }),
        };
        // prepare已检查锁；publish不得出现业务错误或再次容量准入。
        *self
            .owner
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = next;
    }
}
fn prepare_motion(
    candidate: &mut MotionCandidate,
    previous: Option<Arc<super::snapshot::TemporalSnapshot>>,
    prelude: &mut wgpu::CommandEncoder,
) {
    let previous = previous.filter(|p| p.key == candidate.snapshot.key);
    let mut bytes = vec![0_u8; candidate.layout.view_bytes as usize];
    let mut valid_views = 0_u32;
    for current in &candidate.snapshot.views {
        let mut uniform = MotionViewUniform::invalid(
            current.slot,
            candidate.layout.sources,
            candidate.snapshot.key.storage,
            u32::from(current.lod),
        );
        uniform.reserved[0] = candidate.lod_sources;
        if let Some(view) = previous
            .as_ref()
            .and_then(|p| previous_view(current, &p.views))
        {
            uniform.previous_view_projection = view.vp;
            uniform.flags[0] = 1;
            uniform.flags[1] = view.slot;
            valid_views += 1;
        }
        let first = (u64::from(current.slot) * candidate.layout.view_stride) as usize;
        bytes[first..first + 128].copy_from_slice(bytemuck::bytes_of(&uniform));
    }
    if valid_views > 0 {
        let previous = previous.as_ref().expect("有效view必须有同域已提交snapshot");
        prelude.copy_buffer_to_buffer(
            &previous.rows.buffer,
            0,
            &candidate.bindings.previous.buffer,
            0,
            candidate.layout.source_bytes,
        );
    }
    if let Some(skin) = &candidate.skin {
        skin.prepare(
            previous
                .as_ref()
                .filter(|_| valid_views > 0)
                .and_then(|p| p.skin.as_ref()),
            prelude,
        );
    }
    let mut staging = candidate
        .staging
        .take()
        .expect("提交Prelude一次消费预付暂存");
    staging.write_and_copy(prelude, &candidate.bindings.uniform.buffer, &bytes);
    // A immutable copy source、B input/uniform/deferred在Prelude真正完成前保留原票据。
    // 原command另持input/uniform读者，因此Prelude先完成也不会提前退款。
    let owners = (previous, candidate.bindings.clone(), staging);
    xor_gpu::on_encoder_work_done(prelude, move || drop(owners));
}
