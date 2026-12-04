//! 两帧在途、真正取消和Context/slot顺序；只读真实4B GPU结果。
use super::support::{self as f, History};
use crate::{GpuFrameParticipant, GpuFrameSubmission, GpuFrameSubmitError};
use std::sync::{Arc, Mutex};

#[test]
#[ignore = "真实GPU：先encode A/B后submit，B必须读取已提交A；取消不得发布"]
fn tracked_submit_uses_actual_prior_submission_and_cancelled_candidates() {
    let context = f::context();
    let history = Arc::new(Mutex::new(History::default()));
    let seed = f::encode(&context, &history, 11);
    let first = context.submit_frame(seed.commands).unwrap();
    assert!(Arc::ptr_eq(first.context(), &context));
    assert_eq!(first.sequence(), 1);
    assert_eq!(f::mapped_value(&context, &seed.readback), 0);
    let a = f::encode(&context, &history, 22);
    let b = f::encode(&context, &history, 33);
    context.submit_frame(a.commands).unwrap();
    context.submit_frame(b.commands).unwrap();
    assert_eq!(f::mapped_value(&context, &a.readback), 11);
    assert_eq!(f::mapped_value(&context, &b.readback), 22);
    assert_eq!(history.lock().unwrap().receipts, [1, 2, 3]);
    let cancelled = f::encode(&context, &history, 44);
    let old = cancelled.candidate.clone();
    drop(cancelled);
    assert!(old.upgrade().is_none(), "丢命令必须释放候选Rust owner");
    let next = f::encode(&context, &history, 55);
    context.submit_frame(next.commands).unwrap();
    assert_eq!(f::mapped_value(&context, &next.readback), 33);
    assert_eq!(history.lock().unwrap().receipts, [1, 2, 3, 4]);
}

struct Publication(Arc<Mutex<Vec<u64>>>);
impl GpuFrameParticipant for Publication {
    fn prepare(
        &mut self,
        _: &Arc<crate::GpuContext>,
        _: &mut wgpu::CommandEncoder,
    ) -> Result<(), GpuFrameSubmitError> {
        Ok(())
    }
    fn submitted(self: Box<Self>, receipt: &GpuFrameSubmission) {
        self.0.lock().unwrap().push(receipt.sequence());
    }
}
#[test]
#[ignore = "真实GPU：跨Context、重复/未安装slot、倒序提交及普通无参与者帧"]
fn tracked_frame_context_slots_and_reverse_order_are_rejected() {
    let context = f::context();
    let foreign = f::context();
    let owner = Arc::new(Mutex::new(Vec::new()));
    let mut duplicate = context.create_frame_encoder(None);
    duplicate.check_participant(&owner).unwrap();
    duplicate.check_participant(&owner).unwrap();
    let slot = duplicate.claim_participant(&owner).unwrap();
    assert!(matches!(
        duplicate.check_participant(&owner),
        Err(GpuFrameSubmitError::DuplicateParticipant)
    ));
    assert!(matches!(
        duplicate.claim_participant(&owner),
        Err(GpuFrameSubmitError::DuplicateParticipant)
    ));
    slot.install(Box::new(Publication(Arc::clone(&owner))));
    assert!(matches!(
        foreign.submit_frame(duplicate.finish()),
        Err(GpuFrameSubmitError::ContextMismatch)
    ));
    assert!(owner.lock().unwrap().is_empty());
    let mut abandoned = context.create_frame_encoder(None);
    drop(abandoned.claim_participant(&owner).unwrap());
    assert!(matches!(
        context.submit_frame(abandoned.finish()),
        Err(GpuFrameSubmitError::UninstalledParticipant)
    ));
    let mut old = context.create_frame_encoder(None);
    let old_slot = old.claim_participant(&owner).unwrap();
    let old_ordinal = old_slot.ordinal();
    old_slot.install(Box::new(Publication(Arc::clone(&owner))));
    let mut new = context.create_frame_encoder(None);
    let new_slot = new.claim_participant(&owner).unwrap();
    let new_ordinal = new_slot.ordinal();
    assert!(new_ordinal > old_ordinal);
    new_slot.install(Box::new(Publication(Arc::clone(&owner))));
    context.submit_frame(new.finish()).unwrap();
    assert!(matches!(context.submit_frame(old.finish()),
        Err(GpuFrameSubmitError::ParticipantAlreadySubmitted { claim, last_submitted })
        if claim == old_ordinal && last_submitted == new_ordinal));
    assert_eq!(*owner.lock().unwrap(), [1]);
    let empty = context.create_frame_encoder(None);
    let receipt = context.submit_frame(empty.finish()).unwrap();
    assert_eq!(receipt.sequence(), 2);
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: Some(receipt.submission_index().clone()),
            timeout: Some(std::time::Duration::from_secs(30)),
        })
        .unwrap();
}
