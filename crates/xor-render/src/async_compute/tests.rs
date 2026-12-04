//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_compute_task_creation() {
    let task = ComputeTask::new(0, QueueType::Compute)
        .with_priority(10)
        .with_dependencies(vec![1, 2])
        .with_duration(2.5);

    assert_eq!(task.id, 0);
    assert_eq!(task.queue_type, QueueType::Compute);
    assert_eq!(task.priority, 10);
    assert_eq!(task.dependencies, vec![1, 2]);
    assert_eq!(task.estimated_duration, 2.5);
}

#[test]
fn test_compute_queue_submit() {
    let mut queue = ComputeQueue::new(QueueType::Graphics);
    let task = ComputeTask::new(0, QueueType::Graphics);

    queue.submit(task);
    assert_eq!(queue.pending_count(), 1);
    assert!(queue.is_idle());
}

#[test]
fn test_compute_queue_execute() {
    let mut queue = ComputeQueue::new(QueueType::Compute);
    let task = ComputeTask::new(0, QueueType::Compute);

    queue.submit(task);
    let executed = queue.execute_next();

    assert!(executed.is_some());
    assert!(!queue.is_idle());
    assert_eq!(queue.pending_count(), 0);
}

#[test]
fn test_compute_queue_complete() {
    let mut queue = ComputeQueue::new(QueueType::Transfer);
    let task = ComputeTask::new(0, QueueType::Transfer);

    queue.submit(task);
    queue.execute_next();
    queue.complete(0);

    assert!(queue.is_idle());
    assert_eq!(queue.pending_count(), 0);
}

#[test]
fn test_compute_queue_dependencies() {
    let mut queue = ComputeQueue::new(QueueType::Graphics);

    let task1 = ComputeTask::new(0, QueueType::Graphics);
    let task2 = ComputeTask::new(1, QueueType::Graphics).with_dependencies(vec![0]);

    queue.submit(task1);
    queue.submit(task2);

    // 执行task1
    queue.execute_next();
    queue.complete(0);

    // 现在可以执行task2
    let executed = queue.execute_next();
    assert!(executed.is_some());
    assert_eq!(executed.unwrap().id, 1);
}

#[test]
fn test_resource_barrier_creation() {
    let barrier = ResourceBarrier::new(
        0,
        AccessType::Read,
        AccessType::Write,
        QueueType::Graphics,
        QueueType::Compute,
    );

    assert_eq!(barrier.resource_id, 0);
    assert_eq!(barrier.from_access, AccessType::Read);
    assert_eq!(barrier.to_access, AccessType::Write);
    assert!(barrier.is_queue_transition());
    assert!(barrier.is_write_after_read());
}

#[test]
fn test_resource_barrier_read_after_write() {
    let barrier = ResourceBarrier::new(
        0,
        AccessType::Write,
        AccessType::Read,
        QueueType::Compute,
        QueueType::Graphics,
    );

    assert!(barrier.is_read_after_write());
    assert!(!barrier.is_write_after_read());
}

#[test]
fn test_async_executor_creation() {
    let executor = AsyncExecutor::new();
    assert!(executor.is_all_idle());

    let (pending, idle) = executor.get_queue_stats(QueueType::Graphics);
    assert_eq!(pending, 0);
    assert!(idle);
}

#[test]
fn test_async_executor_submit() {
    let mut executor = AsyncExecutor::new();
    let task = ComputeTask::new(0, QueueType::Compute);

    executor.submit_task(task);

    let (pending, _) = executor.get_queue_stats(QueueType::Compute);
    assert_eq!(pending, 1);
}

#[test]
fn test_async_executor_execute_frame() {
    let mut executor = AsyncExecutor::new();
    let task = ComputeTask::new(0, QueueType::Graphics);

    executor.submit_task(task);
    executor.execute_frame(0.016);

    assert!(executor.is_all_idle());
}

#[test]
fn test_async_executor_barriers() {
    let mut executor = AsyncExecutor::new();
    let barrier = ResourceBarrier::new(
        0,
        AccessType::Read,
        AccessType::Write,
        QueueType::Graphics,
        QueueType::Compute,
    );

    executor.add_barrier(barrier);
    assert_eq!(executor.barriers.len(), 1);
}

#[test]
fn test_pipeline_scheduler_graphics() {
    let mut scheduler = PipelineScheduler::new();
    let task_id = scheduler.schedule_graphics(10, vec![]);

    assert_eq!(task_id, 0);
    assert!(!scheduler.is_frame_complete());
}

#[test]
fn test_pipeline_scheduler_compute() {
    let mut scheduler = PipelineScheduler::new();
    let task_id = scheduler.schedule_compute(5, vec![]);

    assert_eq!(task_id, 0);
    scheduler.execute_frame(0.016);
    assert!(scheduler.is_frame_complete());
}

#[test]
fn test_pipeline_scheduler_transfer() {
    let mut scheduler = PipelineScheduler::new();
    let task_id = scheduler.schedule_transfer(1, vec![]);

    assert_eq!(task_id, 0);
}

#[test]
fn test_pipeline_scheduler_dependencies() {
    let mut scheduler = PipelineScheduler::new();

    let task1 = scheduler.schedule_graphics(10, vec![]);
    let _task2 = scheduler.schedule_compute(5, vec![task1]);

    // 需要多次执行来完成依赖链
    for _ in 0..10 {
        scheduler.execute_frame(0.016);
        if scheduler.is_frame_complete() {
            break;
        }
    }

    assert!(scheduler.is_frame_complete());
}

#[test]
fn test_pipeline_scheduler_barrier() {
    let mut scheduler = PipelineScheduler::new();

    scheduler.add_resource_barrier(
        0,
        AccessType::Write,
        AccessType::Read,
        QueueType::Graphics,
        QueueType::Compute,
    );

    assert_eq!(scheduler.executor.barriers.len(), 1);
}

#[test]
fn test_pipeline_scheduler_reset() {
    let mut scheduler = PipelineScheduler::new();

    scheduler.schedule_graphics(10, vec![]);
    scheduler.schedule_compute(5, vec![]);
    scheduler.reset();

    assert!(scheduler.is_frame_complete());
    assert_eq!(scheduler.task_counter, 0);
}
