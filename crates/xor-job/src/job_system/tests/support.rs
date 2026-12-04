//! 小任务/实际执行与Drop阶段阻塞，避免把句柄状态当资源已释放。
use super::super::*;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
#[derive(Clone, Default)]
pub(super) struct Counts {
    pub executed: Arc<AtomicUsize>,
    pub dropped: Arc<AtomicUsize>,
}
impl Counts {
    pub fn executions(&self) -> usize {
        self.executed.load(Ordering::SeqCst)
    }
    pub fn drops(&self) -> usize {
        self.dropped.load(Ordering::SeqCst)
    }
}
pub(super) struct Counting {
    pub identity: u64,
    pub counts: Counts,
}
impl Job for Counting {
    fn execute(&mut self) {
        self.counts.executed.fetch_add(1, Ordering::SeqCst);
    }
}
impl Drop for Counting {
    fn drop(&mut self) {
        self.counts.dropped.fetch_add(1, Ordering::SeqCst);
    }
}
pub(super) fn counting(identity: u64, counts: &Counts) -> Counting {
    Counting {
        identity,
        counts: counts.clone(),
    }
}
pub(super) fn submit<J: Job>(system: &JobSystem, mut job: J) -> DetachedJobHandle {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match system.try_submit_detached(job) {
            Ok(handle) => return handle,
            Err(error) => {
                assert_eq!(error.kind(), TrySubmitErrorKind::Busy);
                job = error.into_job();
                assert!(Instant::now() < deadline, "工作池持续Busy");
                thread::yield_now();
            }
        }
    }
}
pub(super) struct Release {
    release: Option<Sender<()>>,
    started: Receiver<()>,
}
impl Release {
    pub fn await_started(&self) {
        self.started
            .recv_timeout(Duration::from_secs(5))
            .expect("实际worker进入阶段");
    }
    pub fn open(&mut self) {
        if let Some(tx) = self.release.take() {
            let _ = tx.send(());
        }
    }
}
impl Drop for Release {
    fn drop(&mut self) {
        self.open();
    }
}
struct Blocking {
    started: Sender<()>,
    release: Receiver<()>,
    in_drop: bool,
    counts: Counts,
}
impl Blocking {
    fn block(&self) {
        let _ = self.started.send(());
        let _ = self.release.recv();
    }
}
impl Job for Blocking {
    fn execute(&mut self) {
        self.counts.executed.fetch_add(1, Ordering::SeqCst);
        if !self.in_drop {
            self.block();
        }
    }
}
impl Drop for Blocking {
    fn drop(&mut self) {
        if self.in_drop {
            self.block();
        }
        self.counts.dropped.fetch_add(1, Ordering::SeqCst);
    }
}
pub(super) fn blocked(
    system: &JobSystem,
    in_drop: bool,
    counts: &Counts,
) -> (DetachedJobHandle, Release) {
    let (entered, started) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let controller = Release {
        release: Some(release),
        started,
    };
    let handle = submit(
        system,
        Blocking {
            started: entered,
            release: wait,
            in_drop,
            counts: counts.clone(),
        },
    );
    controller.await_started();
    (handle, controller)
}
