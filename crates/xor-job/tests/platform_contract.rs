//! 线程能力准入：原生仍执行真实原工作池，Web明确拒绝且不执行任务。
use xor_job::JobSystem;

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn checked_native_construction_uses_the_existing_worker_lifecycle() {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    struct Count(Arc<AtomicUsize>);
    impl xor_job::Job for Count {
        fn execute(&mut self) {
            self.0.fetch_add(1, Ordering::Release);
        }
    }
    assert!(JobSystem::native_threads_supported());
    let count = Arc::new(AtomicUsize::new(0));
    let pool = JobSystem::try_new(1).unwrap();
    let handle = pool.try_submit_detached(Count(Arc::clone(&count))).unwrap();
    pool.wait_all();
    assert_eq!(count.load(Ordering::Acquire), 1);
    assert_eq!(handle.state(), xor_job::DetachedJobState::Completed);
}

#[cfg(target_arch = "wasm32")]
#[test]
fn browser_cannot_create_a_fake_native_worker_pool() {
    assert!(!JobSystem::native_threads_supported());
    assert!(matches!(
        JobSystem::try_new(1),
        Err(xor_job::JobSystemInitError::UnsupportedPlatform)
    ));
}
