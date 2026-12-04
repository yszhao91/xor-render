//! 调度锁竞争、身份耗尽、跨线程容量与旧依赖空间隔离。
use super::{super::*, support::*};
use std::{
    sync::{atomic::Ordering, Arc, Barrier},
    thread,
};

#[test]
fn busy_and_id_exhaustion_return_original_owner_without_drop() {
    let system = JobSystem::new(1);
    let blocker = Counts::default();
    let (_, mut release) = blocked(&system, false, &blocker);
    let counts = Counts::default();
    let lock = system.deques[0].lock().unwrap();
    let error = system
        .try_submit_detached(counting(41, &counts))
        .unwrap_err();
    assert_eq!(error.kind(), TrySubmitErrorKind::Busy);
    let returned = error.into_job();
    assert_eq!(returned.identity, 41);
    assert_eq!(counts.drops(), 0);
    assert_eq!(system.detached_outstanding(), 1);
    drop(lock);
    system.next_detached_id.store(u64::MAX, Ordering::Release);
    let error = system.try_submit_detached(returned).unwrap_err();
    assert_eq!(error.kind(), TrySubmitErrorKind::IdExhausted);
    assert_eq!(system.detached_outstanding(), 1);
    assert_eq!(counts.drops(), 0);
    drop(error.into_job());
    assert_eq!(counts.drops(), 1);
    release.open();
    system.wait_all();
    assert_eq!(system.detached_outstanding(), 0);
}

#[test]
fn concurrent_submit_cannot_exceed_sixty_four_real_jobs() {
    let system = Arc::new(JobSystem::new(1));
    let counts = Counts::default();
    let (_, mut release) = blocked(&system, false, &counts);
    let gate = Arc::new(Barrier::new(9));
    let mut threads = Vec::new();
    for producer in 0..8 {
        let system = system.clone();
        let gate = gate.clone();
        let counts = counts.clone();
        threads.push(thread::spawn(move || {
            gate.wait();
            let mut accepted = Vec::new();
            for item in 0..16 {
                let mut job = counting(producer * 16 + item, &counts);
                loop {
                    match system.try_submit_detached(job) {
                        Ok(handle) => {
                            accepted.push(handle);
                            break;
                        }
                        Err(error) => {
                            let kind = error.kind();
                            job = error.into_job();
                            if kind == TrySubmitErrorKind::Busy {
                                thread::yield_now();
                                continue;
                            }
                            assert_eq!(kind, TrySubmitErrorKind::Capacity);
                            assert!(system.detached_outstanding() <= MAX_DETACHED_JOBS);
                            drop(job);
                            break;
                        }
                    }
                }
            }
            accepted
        }));
    }
    gate.wait();
    let accepted: Vec<_> = threads
        .into_iter()
        .flat_map(|t| t.join().unwrap())
        .collect();
    assert_eq!(accepted.len(), MAX_DETACHED_JOBS - 1);
    assert_eq!(system.detached_outstanding(), MAX_DETACHED_JOBS);
    assert_eq!(system.detached_capacity(), MAX_DETACHED_JOBS);
    assert!(accepted
        .iter()
        .all(|h| h.state() == DetachedJobState::Queued));
    release.open();
    system.wait_all();
    assert_eq!(counts.executions(), MAX_DETACHED_JOBS);
    assert_eq!(counts.drops(), 129);
    assert_eq!(system.detached_outstanding(), 0);
    assert_eq!(system.completed_count(), 0);
}

#[test]
fn boxed_executor_preserves_identity_and_does_not_use_legacy_ids() {
    let system = JobSystem::new(1);
    let executor: &dyn JobExecutor = &system;
    let counts = Counts::default();
    let blocked_counts = Counts::default();
    let (_, mut release) = blocked(&system, false, &blocked_counts);
    let boxed: Box<dyn Job> = Box::new(counting(77, &counts));
    let pointer = &*boxed as *const dyn Job;
    let lock = system.deques[0].lock().unwrap();
    let rejected = executor.try_submit_detached_boxed(boxed).unwrap_err();
    assert_eq!(rejected.kind(), TrySubmitErrorKind::Busy);
    let same = rejected.into_job();
    assert!(std::ptr::eq(pointer, &*same));
    assert_eq!(counts.drops(), 0);
    drop(lock);
    let handle = executor.try_submit_detached_boxed(same).unwrap();
    let first = system.submit(counting(1, &counts));
    let second = system.submit_with_dependencies(counting(2, &counts), vec![first]);
    assert_eq!((first, second), (0, 1));
    assert_eq!(executor.detached_capacity(), 64);
    assert!(!executor.is_stopping());
    release.open();
    system.wait_all();
    assert_eq!(handle.state(), DetachedJobState::Completed);
    assert!(system.is_completed(first) && system.is_completed(second));
    assert_eq!(system.completed_count(), 2);
    assert_eq!((counts.executions(), counts.drops()), (3, 3));
}

#[test]
fn repeated_terminal_handles_do_not_accumulate_completion_ids() {
    let system = JobSystem::new(2);
    let counts = Counts::default();
    for batch in 0..40 {
        let handles: Vec<_> = (0..25)
            .map(|index| submit(&system, counting(batch * 25 + index, &counts)))
            .collect();
        system.wait_all();
        assert!(handles
            .iter()
            .all(|handle| handle.state() == DetachedJobState::Completed));
        assert_eq!(system.completed_count(), 0);
        assert_eq!(system.detached_outstanding(), 0);
    }
    assert_eq!((counts.executions(), counts.drops()), (1000, 1000));
}
