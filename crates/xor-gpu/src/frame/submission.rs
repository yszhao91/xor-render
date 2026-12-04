//! 同Context全部prepare、唯一submit、全部publish；不等待GPU或呈现。
use super::{
    GpuFrameCommands, GpuFrameSubmitError,
    participant::{Registration, SlotState},
    state::SubmittedOwner,
};
use crate::GpuContext;
use std::sync::Arc;

/// Context工厂提交返回的只读回执，不是GPU完成或Surface呈现成功证明。
/// 不提供Clone/Default/from_parts，不能由裸Queue或SubmissionIndex拼装。
pub struct GpuFrameSubmission {
    context: Arc<GpuContext>,
    sequence: u64,
    index: wgpu::SubmissionIndex,
}
impl GpuFrameSubmission {
    /// 实际执行唯一Queue.submit的Context。
    pub fn context(&self) -> &Arc<GpuContext> {
        &self.context
    }
    /// 本Context实际提交调用的单调序号。
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    /// 供宿主等待/轮询真正GPU完成；读取此值自身不等于完成。
    pub fn submission_index(&self) -> &wgpu::SubmissionIndex {
        &self.index
    }
}
impl GpuContext {
    /// 先全部纯验证/私有prepare，成功才唯一提交并发布所有参与者历史。
    ///
    /// prepare/submitted在同Context提交锁内运行，可信参与者不得递归提交。
    /// wgpu submit没有Result，设备异步validation/loss仍由原设备错误路径处理。
    pub fn submit_frame(
        self: &Arc<Self>,
        frame: GpuFrameCommands,
    ) -> Result<GpuFrameSubmission, GpuFrameSubmitError> {
        if !Arc::ptr_eq(self, &frame.context) {
            return Err(GpuFrameSubmitError::ContextMismatch);
        }
        self.ensure_available()
            .map_err(GpuFrameSubmitError::DeviceLost)?;
        let mut state = self
            .frame_state
            .submission
            .lock()
            .map_err(|_| GpuFrameSubmitError::StatePoisoned)?;
        // Weak不使renderer常驻；清除失效记录，避免反复创建窗口导致目录增长。
        state
            .owners
            .retain(|_, owner| owner.owner.strong_count() != 0);
        let sequence = state
            .sequence
            .checked_add(1)
            .ok_or(GpuFrameSubmitError::SequenceExhausted)?;
        for entry in &frame.participants {
            validate(entry, &state.owners)?;
        }
        let mut prepared = Vec::with_capacity(frame.participants.len());
        for entry in &frame.participants {
            let mut cell = entry
                .cell
                .lock()
                .map_err(|_| GpuFrameSubmitError::StatePoisoned)?;
            let SlotState::Installed(participant) =
                std::mem::replace(&mut *cell, SlotState::Consumed)
            else {
                return Err(GpuFrameSubmitError::UninstalledParticipant);
            };
            prepared.push(participant);
        }
        let prelude = if prepared.is_empty() {
            None
        } else {
            let mut prelude =
                self.device()
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Xor共同帧已准入previous Prelude"),
                    });
            for participant in &mut prepared {
                participant.prepare(self, &mut prelude)?;
            }
            self.ensure_available()
                .map_err(GpuFrameSubmitError::DeviceLost)?;
            Some(prelude.finish())
        };
        // 回调可在参与者prepare期间到达；整批候选Drop，不能半发布previous。
        self.ensure_available()
            .map_err(GpuFrameSubmitError::DeviceLost)?;
        // 所有准备Result已结束；原command只能在这里随Prelude提交一次。
        let index = self
            .queue()
            .submit(prelude.into_iter().chain(std::iter::once(frame.command)));
        state.sequence = sequence;
        for entry in &frame.participants {
            state.owners.insert(
                entry.identity,
                SubmittedOwner {
                    owner: Arc::downgrade(&entry.owner),
                    claim: entry.ordinal,
                },
            );
        }
        let receipt = GpuFrameSubmission {
            context: Arc::clone(self),
            sequence,
            index,
        };
        for participant in prepared {
            participant.submitted(&receipt);
        }
        Ok(receipt)
    }
}
fn validate(
    entry: &Registration,
    submitted: &std::collections::HashMap<usize, SubmittedOwner>,
) -> Result<(), GpuFrameSubmitError> {
    let cell = entry
        .cell
        .lock()
        .map_err(|_| GpuFrameSubmitError::StatePoisoned)?;
    if !matches!(*cell, SlotState::Installed(_)) {
        return Err(GpuFrameSubmitError::UninstalledParticipant);
    }
    if let Some(previous) = submitted.get(&entry.identity) {
        // 登记强owner一直活着；Weak升级且数据指针相同才是同参与者。
        if previous
            .owner
            .upgrade()
            .is_some_and(|owner| Arc::ptr_eq(&owner, &entry.owner))
            && entry.ordinal <= previous.claim
        {
            return Err(GpuFrameSubmitError::ParticipantAlreadySubmitted {
                claim: entry.ordinal,
                last_submitted: previous.claim,
            });
        }
    }
    Ok(())
}
