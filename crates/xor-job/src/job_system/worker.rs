//! 本地后进先出、跨线程先入先出；依赖检查和执行与队列锁分离。
use super::{
    execution,
    queue::{JobKind, JobWrapper, WorkStealingDeque},
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
pub(super) struct Worker {
    pub(super) thread: Option<JoinHandle<()>>,
}
impl Worker {
    // Web保留原调度类型的编译合同，但平台准入禁止创建线程；不提供同步替代。
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn new(
        id: usize,
        queues: Arc<Vec<Mutex<WorkStealingDeque>>>,
        running: Arc<AtomicBool>,
        completed: Arc<Mutex<Vec<u64>>>,
        outstanding: Arc<AtomicUsize>,
    ) -> Self {
        let thread = thread::spawn(move || {
            while running.load(Ordering::Acquire) {
                let local = queues[id].lock().unwrap_or_else(|e| e.into_inner()).pop();
                let Some(job) = local.or_else(|| steal(id, &queues)) else {
                    thread::sleep(Duration::from_millis(1));
                    continue;
                };
                let ready = match &job.kind {
                    JobKind::Detached(_) => true,
                    JobKind::Legacy { dependencies, .. } => {
                        let ids = completed.lock().unwrap_or_else(|e| e.into_inner());
                        dependencies.iter().all(|dep| ids.contains(dep))
                    }
                };
                if ready {
                    execution::run(
                        job,
                        &completed,
                        &outstanding,
                        !running.load(Ordering::Acquire),
                    );
                } else {
                    queues[id]
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .defer(job);
                    thread::yield_now();
                }
            }
        });
        Self {
            thread: Some(thread),
        }
    }
}
fn steal(id: usize, queues: &[Mutex<WorkStealingDeque>]) -> Option<JobWrapper> {
    queues.iter().enumerate().find_map(|(i, q)| {
        (i != id)
            .then(|| q.lock().unwrap_or_else(|e| e.into_inner()).steal())
            .flatten()
    })
}
