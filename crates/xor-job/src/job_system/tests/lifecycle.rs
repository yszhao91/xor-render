//! 实际worker退出、析构、panic隔离和排队取消合同。
use super::{super::*, support::*};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};

#[test]
fn running_cancel_and_handle_drop_do_not_release_real_job() {
    let system = JobSystem::new(1);
    let counts = Counts::default();
    let (handle, mut release) = blocked(&system, false, &counts);
    handle.request_cancel();
    assert!(handle.cancel_requested());
    assert_eq!(handle.state(), DetachedJobState::Running);
    assert_eq!(system.detached_outstanding(), 1);
    drop(handle);
    assert_eq!(counts.drops(), 0);
    assert_eq!(system.detached_outstanding(), 1);
    release.open();
    system.wait_all();
    assert_eq!((counts.executions(), counts.drops()), (1, 1));
    assert_eq!(system.completed_count(), 0);
}

#[test]
fn actual_job_drop_finishes_before_terminal_and_wait_all() {
    let system = Arc::new(JobSystem::new(1));
    let counts = Counts::default();
    let (handle, mut release) = blocked(&system, true, &counts);
    let (entered, waiting) = mpsc::channel();
    let finished = Arc::new(AtomicBool::new(false));
    let waiter = {
        let system = system.clone();
        let finished = finished.clone();
        thread::spawn(move || {
            entered.send(()).unwrap();
            system.wait_all();
            finished.store(true, Ordering::Release);
        })
    };
    waiting.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(handle.state(), DetachedJobState::Running);
    assert_eq!(system.detached_outstanding(), 1);
    assert_eq!(counts.drops(), 0);
    assert!(!finished.load(Ordering::Acquire));
    release.open();
    waiter.join().unwrap();
    assert!(finished.load(Ordering::Acquire));
    assert_eq!(handle.state(), DetachedJobState::Completed);
    assert_eq!(counts.drops(), 1);
    assert_eq!(system.detached_outstanding(), 0);
}

#[test]
fn queued_cancel_skips_execute_but_waits_actual_drop() {
    let system = JobSystem::new(1);
    let blocker = Counts::default();
    let (_, mut release) = blocked(&system, false, &blocker);
    let counts = Counts::default();
    let handle = submit(&system, counting(7, &counts));
    handle.request_cancel();
    assert_eq!(handle.state(), DetachedJobState::Queued);
    assert_eq!((counts.executions(), counts.drops()), (0, 0));
    assert_eq!(system.detached_outstanding(), 2);
    release.open();
    system.wait_all();
    assert_eq!(handle.state(), DetachedJobState::CancelledBeforeRun);
    assert_eq!((counts.executions(), counts.drops()), (0, 1));
    assert_eq!(system.completed_count(), 0);
}

struct Panicking {
    execute_panic: bool,
    counts: Counts,
}
impl Job for Panicking {
    fn execute(&mut self) {
        if self.execute_panic {
            panic!("测试执行panic");
        }
    }
}
impl Drop for Panicking {
    fn drop(&mut self) {
        self.counts.dropped.fetch_add(1, Ordering::SeqCst);
        if !self.execute_panic {
            panic!("测试析构panic");
        }
    }
}
#[test]
fn execute_and_drop_panics_fail_handle_without_killing_worker() {
    let system = JobSystem::new(1);
    for execute_panic in [true, false] {
        let counts = Counts::default();
        let handle = submit(
            &system,
            Panicking {
                execute_panic,
                counts: counts.clone(),
            },
        );
        system.wait_all();
        assert_eq!(handle.state(), DetachedJobState::Failed);
        assert_eq!(counts.drops(), 1);
        assert_eq!(system.detached_outstanding(), 0);
        let next = Counts::default();
        let healthy = submit(&system, counting(9, &next));
        system.wait_all();
        assert_eq!(healthy.state(), DetachedJobState::Completed);
        assert_eq!((next.executions(), next.drops()), (1, 1));
    }
    assert_eq!(system.completed_count(), 0);
}

#[test]
fn shutdown_terminalizes_queued_jobs_after_real_running_exit() {
    let mut system = JobSystem::new(1);
    let counts = Counts::default();
    let (running, mut release) = blocked(&system, false, &counts);
    let queued_counts = Counts::default();
    let queued = submit(&system, counting(3, &queued_counts));
    let running_flag = system.running.clone();
    let exiting = thread::spawn(move || {
        system.shutdown();
        system
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while running_flag.load(Ordering::Acquire) {
        assert!(std::time::Instant::now() < deadline, "shutdown实际关闭准入");
        thread::yield_now();
    }
    assert_eq!(running.state(), DetachedJobState::Running);
    assert!(!queued.is_terminal());
    release.open();
    let system = exiting.join().unwrap();
    assert_eq!(running.state(), DetachedJobState::Completed);
    assert_eq!(queued.state(), DetachedJobState::CancelledBeforeRun);
    assert_eq!((queued_counts.executions(), queued_counts.drops()), (0, 1));
    assert_eq!(system.detached_outstanding(), 0);
    assert!(system.is_stopping());
    let error = system
        .try_submit_detached(counting(10, &queued_counts))
        .unwrap_err();
    assert_eq!(error.kind(), TrySubmitErrorKind::Stopping);
    assert_eq!(error.into_job().identity, 10);
}
