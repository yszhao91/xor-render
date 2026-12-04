//! 原所有者的scheduling职责；复用同一模型和执行合同。
use super::*;

/// 管线调度器
pub struct PipelineScheduler {
    pub(super) executor: AsyncExecutor,
    pub(super) task_counter: u32,
}

impl PipelineScheduler {
    pub fn new() -> Self {
        Self {
            executor: AsyncExecutor::new(),
            task_counter: 0,
        }
    }

    pub fn schedule_graphics(&mut self, priority: u32, deps: Vec<u32>) -> u32 {
        let task_id = self.task_counter;
        self.task_counter += 1;

        let task = ComputeTask::new(task_id, QueueType::Graphics)
            .with_priority(priority)
            .with_dependencies(deps);

        self.executor.submit_task(task);
        task_id
    }

    pub fn schedule_compute(&mut self, priority: u32, deps: Vec<u32>) -> u32 {
        let task_id = self.task_counter;
        self.task_counter += 1;

        let task = ComputeTask::new(task_id, QueueType::Compute)
            .with_priority(priority)
            .with_dependencies(deps);

        self.executor.submit_task(task);
        task_id
    }

    pub fn schedule_transfer(&mut self, priority: u32, deps: Vec<u32>) -> u32 {
        let task_id = self.task_counter;
        self.task_counter += 1;

        let task = ComputeTask::new(task_id, QueueType::Transfer)
            .with_priority(priority)
            .with_dependencies(deps);

        self.executor.submit_task(task);
        task_id
    }

    pub fn add_resource_barrier(
        &mut self,
        resource_id: u32,
        from_access: AccessType,
        to_access: AccessType,
        from_queue: QueueType,
        to_queue: QueueType,
    ) {
        let barrier =
            ResourceBarrier::new(resource_id, from_access, to_access, from_queue, to_queue);
        self.executor.add_barrier(barrier);
    }

    pub fn execute_frame(&mut self, delta_time: f32) {
        self.executor.execute_frame(delta_time);
    }

    pub fn is_frame_complete(&self) -> bool {
        self.executor.is_all_idle()
    }

    pub fn reset(&mut self) {
        self.executor = AsyncExecutor::new();
        self.task_counter = 0;
    }
}

impl Default for PipelineScheduler {
    fn default() -> Self {
        Self::new()
    }
}
