//! 旧依赖提交保留阻塞API；独立提交只用try_lock和checked原子准入。
use super::{
    detached::{
        DetachedJobHandle, DetachedState, TrySubmitError, TrySubmitErrorKind, MAX_DETACHED_JOBS,
    },
    execution,
    job::{Job, JobExecutor},
    queue::{JobKind, JobWrapper, WorkStealingDeque},
    worker::Worker,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex, MutexGuard,
    },
    thread,
    time::Duration,
};

/// 应用生命周期内共享工作池；shutdown等待真实运行任务退出。
pub struct JobSystem {
    workers: Vec<Worker>,
    pub(super) deques: Arc<Vec<Mutex<WorkStealingDeque>>>,
    pub(super) running: Arc<AtomicBool>,
    next_job_id: Mutex<u64>,
    completed_jobs: Arc<Mutex<Vec<u64>>>,
    detached_outstanding: Arc<AtomicUsize>,
    pub(super) next_detached_id: AtomicU64,
    next_queue: AtomicUsize,
}
impl JobSystem {
    /// 原生工作池；浏览器调用try_new取得明确的平台拒绝。
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(num_workers: usize) -> Self {
        let count = if num_workers == 0 {
            num_cpus::get().max(1)
        } else {
            num_workers
        };
        let deques = Arc::new(
            (0..count)
                .map(|_| Mutex::new(WorkStealingDeque::default()))
                .collect(),
        );
        let running = Arc::new(AtomicBool::new(true));
        let completed_jobs = Arc::new(Mutex::new(Vec::new()));
        let detached_outstanding = Arc::new(AtomicUsize::new(0));
        let workers = (0..count)
            .map(|id| {
                Worker::new(
                    id,
                    Arc::clone(&deques),
                    Arc::clone(&running),
                    Arc::clone(&completed_jobs),
                    Arc::clone(&detached_outstanding),
                )
            })
            .collect();
        Self {
            workers,
            deques,
            running,
            next_job_id: Mutex::new(0),
            completed_jobs,
            detached_outstanding,
            next_detached_id: AtomicU64::new(0),
            next_queue: AtomicUsize::new(0),
        }
    }
    pub fn submit<J: Job>(&self, job: J) -> u64 {
        self.submit_with_dependencies(job, Vec::new())
    }
    pub fn submit_with_dependencies<J: Job>(&self, job: J, dependencies: Vec<u64>) -> u64 {
        let id = {
            let mut next = self.next_job_id.lock().unwrap_or_else(|e| e.into_inner());
            let id = *next;
            *next = next.checked_add(1).expect("旧任务身份耗尽");
            id
        };
        let target = self
            .deques
            .iter()
            .enumerate()
            .min_by_key(|(_, q)| q.lock().unwrap_or_else(|e| e.into_inner()).len())
            .map(|(i, _)| i)
            .expect("工作池至少一个线程");
        self.deques[target]
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(JobWrapper {
                job: Box::new(job),
                kind: JobKind::Legacy { id, dependencies },
            });
        id
    }
    /// 不等待调度锁，失败时任务及真实额度仍属于调用者。
    pub fn try_submit_detached<J: Job>(
        &self,
        job: J,
    ) -> Result<DetachedJobHandle, TrySubmitError<J>> {
        let (mut queue, state) = match self.admit_detached() {
            Ok(admitted) => admitted,
            Err(kind) => return Err(TrySubmitError::from_kind(kind, job)),
        };
        let handle = DetachedJobHandle(Arc::clone(&state));
        queue.push(JobWrapper {
            job: Box::new(job),
            kind: JobKind::Detached(state),
        });
        Ok(handle)
    }
    fn admit_detached(
        &self,
    ) -> Result<(MutexGuard<'_, WorkStealingDeque>, Arc<DetachedState>), TrySubmitErrorKind> {
        if self.is_stopping() {
            return Err(TrySubmitErrorKind::Stopping);
        }
        let start = self.next_queue.fetch_add(1, Ordering::Relaxed) % self.deques.len();
        for offset in 0..self.deques.len() {
            let Ok(queue) = self.deques[(start + offset) % self.deques.len()].try_lock() else {
                continue;
            };
            if self.is_stopping() {
                return Err(TrySubmitErrorKind::Stopping);
            }
            if self
                .detached_outstanding
                .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                    (n < MAX_DETACHED_JOBS).then_some(n + 1)
                })
                .is_err()
            {
                return Err(TrySubmitErrorKind::Capacity);
            }
            let Ok(id) =
                self.next_detached_id
                    .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1))
            else {
                self.detached_outstanding.fetch_sub(1, Ordering::AcqRel);
                return Err(TrySubmitErrorKind::IdExhausted);
            };
            return Ok((queue, DetachedState::new(id)));
        }
        Err(TrySubmitErrorKind::Busy)
    }
    /// 同时等待旧依赖任务与独立任务真实执行/析构结束。
    pub fn wait_all(&self) {
        loop {
            let empty = self
                .deques
                .iter()
                .all(|q| q.lock().unwrap_or_else(|e| e.into_inner()).is_empty());
            let completed = self.completed_count() as u64;
            let submitted = *self.next_job_id.lock().unwrap_or_else(|e| e.into_inner());
            if empty
                && self.detached_outstanding() == 0
                && (completed == submitted || self.is_stopping())
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
    pub fn num_workers(&self) -> usize {
        self.workers.len()
    }
    pub fn completed_count(&self) -> usize {
        self.completed_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }
    pub fn is_completed(&self, id: u64) -> bool {
        self.completed_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&id)
    }
    pub fn is_stopping(&self) -> bool {
        !self.running.load(Ordering::Acquire)
    }
    pub fn detached_outstanding(&self) -> usize {
        self.detached_outstanding.load(Ordering::Acquire)
    }
    pub fn detached_capacity(&self) -> usize {
        MAX_DETACHED_JOBS
    }
    /// 停止新准入，等待运行工作，再在锁外析构/终结未执行任务。
    pub fn shutdown(&mut self) {
        self.running.store(false, Ordering::Release);
        for worker in &mut self.workers {
            if let Some(thread) = worker.thread.take() {
                let _ = thread.join();
            }
        }
        for queue in self.deques.iter() {
            loop {
                let next = queue.lock().unwrap_or_else(|e| e.into_inner()).pop();
                let Some(job) = next else {
                    break;
                };
                execution::run(job, &self.completed_jobs, &self.detached_outstanding, true);
            }
        }
    }
}
impl JobExecutor for JobSystem {
    fn try_submit_detached_boxed(
        &self,
        job: Box<dyn Job>,
    ) -> Result<DetachedJobHandle, TrySubmitError<Box<dyn Job>>> {
        let (mut queue, state) = match self.admit_detached() {
            Ok(admitted) => admitted,
            Err(kind) => return Err(TrySubmitError::from_kind(kind, job)),
        };
        let handle = DetachedJobHandle(Arc::clone(&state));
        queue.push(JobWrapper {
            job,
            kind: JobKind::Detached(state),
        });
        Ok(handle)
    }
    fn detached_capacity(&self) -> usize {
        self.detached_capacity()
    }
    fn is_stopping(&self) -> bool {
        self.is_stopping()
    }
}
impl Drop for JobSystem {
    fn drop(&mut self) {
        self.shutdown();
    }
}
