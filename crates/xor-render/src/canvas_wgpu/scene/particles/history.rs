//! 由原TemporalParticipant一次prepare/publish；不是另一次queue提交或作者状态。
use super::{
    abi, clock,
    owner::{OwnedBuffer, ReadyEmitter},
};
use std::sync::{atomic::Ordering, Arc, Mutex};
use xor_gpu::{GpuFrameSubmission, GpuFrameSubmitError};
#[derive(Default)]
pub(super) struct Submitted {
    claim: u64,
    sequence: Option<u64>,
    emitters: Vec<SubmittedEmitter>,
}
struct SubmittedEmitter {
    id: String,
    parameters: crate::canvas_scene::CanvasParticleParameters,
    clock: clock::Clock,
    particles: Arc<OwnedBuffer>,
}
#[derive(Default)]
pub(super) struct ParticleSubmittedState(Mutex<Submitted>);
/// 所有票据/GPU对象/暂存都已在encode前付费。prepare只录late Copy和小UB。
pub(in crate::canvas_wgpu) struct ParticleSubmission {
    pub(super) owner: Arc<ParticleSubmittedState>,
    pub(super) ready: Vec<ReadyEmitter>,
    pub(super) time: f64,
    pub(super) prepared: bool,
    pub(super) diagnostics: Arc<Mutex<crate::production::ParticleDiagnostics>>,
    published: Vec<SubmittedEmitter>,
}
impl ParticleSubmission {
    pub(super) fn new(
        owner: Arc<ParticleSubmittedState>,
        ready: Vec<ReadyEmitter>,
        time: f64,
        diagnostics: Arc<Mutex<crate::production::ParticleDiagnostics>>,
    ) -> Self {
        let published = Vec::with_capacity(ready.len());
        Self {
            owner,
            ready,
            time,
            prepared: false,
            diagnostics,
            published,
        }
    }
    pub(in crate::canvas_wgpu) fn prepare(
        &mut self,
        claim: u64,
        prelude: &mut wgpu::CommandEncoder,
    ) -> Result<(), GpuFrameSubmitError> {
        if self.prepared {
            return Err(GpuFrameSubmitError::Preparation("重复粒子prepare".into()));
        }
        let previous = self
            .owner
            .0
            .lock()
            .map_err(|_| GpuFrameSubmitError::StatePoisoned)?;
        if previous.claim >= claim {
            return Err(GpuFrameSubmitError::ParticipantAlreadySubmitted {
                claim,
                last_submitted: previous.claim,
            });
        }
        let mut facts = crate::production::ParticleDiagnostics::default();
        for ready in &mut self.ready {
            if !ready.encoded.load(Ordering::Acquire) {
                return Err(GpuFrameSubmitError::Preparation(
                    "粒子simulate/compact未实际编码".into(),
                ));
            }
            let old = previous.emitters.iter().find(|e| e.id == ready.id);
            let compatible = old.filter(|e| clock::same_recipe(e.parameters, ready.parameters));
            let advance = clock::advance(compatible.map(|e| e.clock), self.time, ready.parameters);
            let valid = compatible.filter(|_| !advance.reset);
            if let Some(old) = valid {
                prelude.copy_buffer_to_buffer(
                    &old.particles.buffer,
                    0,
                    &ready.buffers.input.buffer,
                    0,
                    old.particles.lease.bytes(),
                );
            }
            let bytes = abi::control(ready.parameters, &advance, valid.is_some());
            let mut staging = ready.staging.take().expect("每帧粒子控制暂存只消费一次");
            staging.write_and_copy(prelude, &ready.buffers.control.buffer, &bytes);
            let old_owner = valid.map(|e| e.particles.clone());
            let current = ready.buffers.clone();
            xor_gpu::on_encoder_work_done(prelude, move || drop((old_owner, current, staging)));
            ready.clock = advance.clock;
            facts.emitter_count += 1;
            facts.capacity += ready.parameters.capacity;
            facts.fixed_steps += advance.steps;
            facts.reset_for_backlog_or_seek += u32::from(advance.reset);
            facts.reset_for_recipe += u32::from(old.is_some() && compatible.is_none());
            facts.spawn_overflow_dropped += advance.overflow;
            facts.logical_buffer_bytes += ready.buffers.leases().map(|l| l.bytes()).sum::<u64>();
        }
        facts.last_submitted_sequence = previous.sequence;
        *self
            .diagnostics
            .lock()
            .map_err(|_| GpuFrameSubmitError::StatePoisoned)? = facts;
        self.prepared = true;
        Ok(())
    }
    pub(in crate::canvas_wgpu) fn submitted(mut self, receipt: &GpuFrameSubmission, claim: u64) {
        assert!(self.prepared);
        // Vec目录已在冷计划预分配；publish无GPU分配/额度分支。
        for r in self.ready.drain(..) {
            self.published.push(SubmittedEmitter {
                id: r.id,
                parameters: r.parameters,
                clock: r.clock,
                particles: r.buffers.output,
            });
        }
        *self.owner.0.lock().expect("已通过prepare的原粒子提交锁") = Submitted {
            claim,
            sequence: Some(receipt.sequence()),
            emitters: std::mem::take(&mut self.published),
        };
        self.diagnostics
            .lock()
            .expect("粒子事实锁")
            .last_submitted_sequence = Some(receipt.sequence());
    }
}
impl super::owner::ParticleBuffers {
    pub(super) fn leases(
        &self,
    ) -> impl Iterator<Item = &crate::canvas_wgpu::resource_budget::ResourceLease> {
        [
            &self.input,
            &self.output,
            &self.live,
            &self.indirect,
            &self.control,
            &self.view,
        ]
        .into_iter()
        .map(|b| &b.lease)
    }
}
