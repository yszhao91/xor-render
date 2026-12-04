//! 异步计算系统。
//!
//! 支持 GPU 多队列并行执行，提升渲染管线吞吐量。

use std::collections::{HashMap, VecDeque};

/// 计算队列类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QueueType {
    Graphics,
    Compute,
    Transfer,
}

/// 计算任务
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ComputeTask {
    pub id: u32,
    pub queue_type: QueueType,
    pub priority: u32,
    pub dependencies: Vec<u32>,
    pub estimated_duration: f32,
}

impl ComputeTask {
    pub fn new(id: u32, queue_type: QueueType) -> Self {
        Self {
            id,
            queue_type,
            priority: 0,
            dependencies: Vec::new(),
            estimated_duration: 1.0,
        }
    }

    pub fn with_priority(mut self, priority: u32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_dependencies(mut self, deps: Vec<u32>) -> Self {
        self.dependencies = deps;
        self
    }

    pub fn with_duration(mut self, duration: f32) -> Self {
        self.estimated_duration = duration;
        self
    }
}

/// 计算队列
pub struct ComputeQueue {
    queue_type: QueueType,
    tasks: VecDeque<ComputeTask>,
    executing: Option<ComputeTask>,
    completed: Vec<u32>,
}

impl ComputeQueue {
    pub fn new(queue_type: QueueType) -> Self {
        Self {
            queue_type,
            tasks: VecDeque::new(),
            executing: None,
            completed: Vec::new(),
        }
    }

    pub fn submit(&mut self, task: ComputeTask) {
        self.tasks.push_back(task);
    }

    /// 返回该队列承载的任务类型。
    pub fn queue_type(&self) -> QueueType {
        self.queue_type
    }

    pub fn can_execute(&self, task: &ComputeTask) -> bool {
        task.dependencies
            .iter()
            .all(|dep| self.completed.contains(dep))
    }

    pub fn execute_next(&mut self) -> Option<ComputeTask> {
        if self.executing.is_some() {
            return None;
        }

        // 找到第一个依赖满足的任务
        let pos = self.tasks.iter().position(|t| self.can_execute(t))?;
        let task = self.tasks.remove(pos)?;
        self.executing = Some(task.clone());
        Some(task)
    }

    pub fn complete(&mut self, task_id: u32) {
        if let Some(task) = &self.executing {
            if task.id == task_id {
                self.completed.push(task_id);
                self.executing = None;
            }
        }
    }

    pub fn is_idle(&self) -> bool {
        self.executing.is_none()
    }

    pub fn pending_count(&self) -> usize {
        self.tasks.len()
    }
}

/// 异步执行器
pub struct AsyncExecutor {
    queues: HashMap<QueueType, ComputeQueue>,
    barriers: Vec<ResourceBarrier>,
    frame_time: f32,
    global_completed: Vec<u32>,
}

impl AsyncExecutor {
    pub fn new() -> Self {
        let mut queues = HashMap::new();
        queues.insert(QueueType::Graphics, ComputeQueue::new(QueueType::Graphics));
        queues.insert(QueueType::Compute, ComputeQueue::new(QueueType::Compute));
        queues.insert(QueueType::Transfer, ComputeQueue::new(QueueType::Transfer));

        Self {
            queues,
            barriers: Vec::new(),
            frame_time: 0.0,
            global_completed: Vec::new(),
        }
    }

    pub fn submit_task(&mut self, task: ComputeTask) {
        if let Some(queue) = self.queues.get_mut(&task.queue_type) {
            queue.submit(task);
        }
    }

    pub fn add_barrier(&mut self, barrier: ResourceBarrier) {
        self.barriers.push(barrier);
    }

    #[allow(dead_code)]
    fn is_task_ready(&self, task: &ComputeTask) -> bool {
        task.dependencies
            .iter()
            .all(|dep| self.global_completed.contains(dep))
    }

    pub fn execute_frame(&mut self, delta_time: f32) {
        self.frame_time += delta_time;

        // 收集所有可执行的任务
        let mut tasks_to_execute = Vec::new();

        for (queue_type, queue) in &self.queues {
            if queue.is_idle() {
                if let Some(pos) = queue.tasks.iter().position(|t| {
                    t.dependencies
                        .iter()
                        .all(|dep| self.global_completed.contains(dep))
                }) {
                    tasks_to_execute.push((*queue_type, pos));
                }
            }
        }

        // 执行收集到的任务
        for (queue_type, pos) in tasks_to_execute {
            if let Some(queue) = self.queues.get_mut(&queue_type) {
                if let Some(task) = queue.tasks.remove(pos) {
                    let task_id = task.id;
                    queue.executing = Some(task);
                    queue.complete(task_id);
                    self.global_completed.push(task_id);
                }
            }
        }
    }

    pub fn is_all_idle(&self) -> bool {
        self.queues
            .values()
            .all(|q| q.is_idle() && q.pending_count() == 0)
    }

    pub fn get_queue_stats(&self, queue_type: QueueType) -> (usize, bool) {
        if let Some(queue) = self.queues.get(&queue_type) {
            (queue.pending_count(), queue.is_idle())
        } else {
            (0, true)
        }
    }
}

impl Default for AsyncExecutor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;

#[path = "async_compute/scheduling.rs"]
mod scheduling;
pub use scheduling::PipelineScheduler;
#[path = "async_compute/barriers.rs"]
mod barriers;
pub use barriers::AccessType;
pub use barriers::ResourceBarrier;
