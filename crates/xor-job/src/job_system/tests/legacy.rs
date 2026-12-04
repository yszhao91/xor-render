use super::super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{sync::Arc, thread};

struct TestJob {
    counter: Arc<AtomicUsize>,
    value: usize,
}

impl Job for TestJob {
    fn execute(&mut self) {
        self.counter.fetch_add(self.value, Ordering::SeqCst);
        thread::sleep(std::time::Duration::from_millis(10));
    }

    fn name(&self) -> &str {
        "TestJob"
    }
}

#[test]
fn test_job_system() {
    let system = JobSystem::new(4);
    let counter = Arc::new(AtomicUsize::new(0));

    for i in 0..10 {
        system.submit(TestJob {
            counter: Arc::clone(&counter),
            value: i,
        });
    }

    system.wait_all();
    assert_eq!(counter.load(Ordering::SeqCst), 45); // 0+1+2+...+9 = 45
}

#[test]
fn test_job_dependencies() {
    let system = JobSystem::new(4);
    let counter = Arc::new(AtomicUsize::new(0));

    let job1 = system.submit(TestJob {
        counter: Arc::clone(&counter),
        value: 10,
    });

    let job2 = system.submit_with_dependencies(
        TestJob {
            counter: Arc::clone(&counter),
            value: 20,
        },
        vec![job1],
    );

    system.wait_all();
    assert!(system.is_completed(job1));
    assert!(system.is_completed(job2));
    assert_eq!(counter.load(Ordering::SeqCst), 30);
}

#[test]
fn test_work_stealing() {
    let system = JobSystem::new(2);
    let counter = Arc::new(AtomicUsize::new(0));

    // 多任务触发跨线程窃取。
    for i in 0..20 {
        system.submit(TestJob {
            counter: Arc::clone(&counter),
            value: i,
        });
    }

    system.wait_all();
    assert_eq!(counter.load(Ordering::SeqCst), 190); // 0至19的和。
}

#[test]
fn test_num_workers() {
    let system = JobSystem::new(8);
    assert_eq!(system.num_workers(), 8);
}

#[test]
fn test_completed_count() {
    let system = JobSystem::new(4);
    let counter = Arc::new(AtomicUsize::new(0));

    for i in 0..5 {
        system.submit(TestJob {
            counter: Arc::clone(&counter),
            value: i,
        });
    }

    system.wait_all();
    assert_eq!(system.completed_count(), 5);
}
