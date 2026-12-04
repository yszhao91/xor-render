//! 第二prepare拒绝必须连第一Prelude及原command一起取消，不半发布。
use super::support::{self as f, Candidate, History};
use crate::GpuFrameSubmitError;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

#[test]
#[ignore = "真实GPU：第二prepare失败无Queue command副作用/无半历史/候选owner释放"]
fn failed_second_prepare_drops_entire_unsubmitted_frame_and_candidates() {
    let context = f::context();
    let first = Arc::new(Mutex::new(History::default()));
    let seed = f::encode(&context, &first, 11);
    context.submit_frame(seed.commands).unwrap();
    let previous = first.lock().unwrap().previous.as_ref().unwrap().clone();
    let second = Arc::new(Mutex::new(History::default()));
    let marker = f::buffer(&context, 123, false);
    let update = f::buffer(&context, 999, false);
    let prepares = Arc::new(AtomicUsize::new(0));
    let publications = Arc::new(AtomicUsize::new(0));
    let dropped = Arc::new(AtomicUsize::new(0));
    let mut frame = context.create_frame_encoder(None);
    frame.copy_buffer_to_buffer(&update, 0, &marker, 0, 4);
    let mut weak = Vec::new();
    for (history, rejected) in [(&first, false), (&second, true)] {
        let snapshot = f::buffer(&context, 0, false);
        weak.push(Arc::downgrade(&snapshot));
        let slot = frame.claim_participant(history).unwrap();
        slot.install(Box::new(Candidate {
            history: Arc::clone(history),
            snapshot,
            input: f::buffer(&context, 0, false),
            prepares: Arc::clone(&prepares),
            publications: Arc::clone(&publications),
            rejected,
            dropped: Arc::clone(&dropped),
        }));
    }
    assert!(matches!(context.submit_frame(frame.finish()),
        Err(GpuFrameSubmitError::Preparation(reason)) if reason == "第二参与者拒绝"));
    assert_eq!(prepares.load(Ordering::SeqCst), 2);
    assert_eq!(publications.load(Ordering::SeqCst), 0);
    assert_eq!(dropped.load(Ordering::SeqCst), 2);
    assert!(weak.iter().all(|owner| owner.upgrade().is_none()));
    assert!(Arc::ptr_eq(
        first.lock().unwrap().previous.as_ref().unwrap(),
        &previous
    ));
    assert_eq!(first.lock().unwrap().receipts, [1]);
    assert!(second.lock().unwrap().previous.is_none());
    assert_eq!(
        f::actual_value(&context, &marker),
        123,
        "原command不能偷偷提交"
    );
    let empty = context.create_frame_encoder(None);
    assert_eq!(
        context.submit_frame(empty.finish()).unwrap().sequence(),
        3,
        "只有seed、独立读取和本次empty是实际提交"
    );
}
