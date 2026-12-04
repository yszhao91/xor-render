//! 原所有者的loading职责；复用同一模型和执行合同。
use super::*;

/// 加载任务
#[derive(Debug, Clone)]
pub struct LoadTask {
    pub id: u32,
    pub name: String,
    pub priority: u32,
    pub dependencies: Vec<u32>,
    pub estimated_time: f32,
}

impl LoadTask {
    pub fn new(id: u32, name: String) -> Self {
        Self {
            id,
            name,
            priority: 0,
            dependencies: Vec::new(),
            estimated_time: 1.0,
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

    pub fn with_estimated_time(mut self, time: f32) -> Self {
        self.estimated_time = time;
        self
    }
}

/// 并行加载器
pub struct ParallelLoader {
    pub(super) tasks: HashMap<u32, LoadTask>,
    pub(super) completed: Vec<u32>,
    pub(super) in_progress: Vec<u32>,
    pub(super) max_parallel: usize,
}

impl ParallelLoader {
    pub fn new(max_parallel: usize) -> Self {
        Self {
            tasks: HashMap::new(),
            completed: Vec::new(),
            in_progress: Vec::new(),
            max_parallel,
        }
    }

    pub fn add_task(&mut self, task: LoadTask) {
        self.tasks.insert(task.id, task);
    }

    pub fn can_start(&self, task: &LoadTask) -> bool {
        task.dependencies
            .iter()
            .all(|dep| self.completed.contains(dep))
    }

    pub fn update(&mut self) -> Vec<u32> {
        let mut newly_completed = Vec::new();

        // 模拟完成正在进行的任务
        for &task_id in &self.in_progress {
            newly_completed.push(task_id);
        }

        for task_id in &newly_completed {
            self.completed.push(*task_id);
        }
        self.in_progress.clear();

        // 启动新任务
        let mut ready_tasks: Vec<_> = self
            .tasks
            .values()
            .filter(|t| !self.completed.contains(&t.id) && !self.in_progress.contains(&t.id))
            .filter(|t| self.can_start(t))
            .collect();

        // 按优先级排序
        ready_tasks.sort_by_key(|t| std::cmp::Reverse(t.priority));

        for task in ready_tasks
            .iter()
            .take(self.max_parallel - self.in_progress.len())
        {
            self.in_progress.push(task.id);
        }

        newly_completed
    }

    pub fn is_complete(&self) -> bool {
        self.completed.len() == self.tasks.len()
    }

    pub fn progress(&self) -> f32 {
        if self.tasks.is_empty() {
            1.0
        } else {
            self.completed.len() as f32 / self.tasks.len() as f32
        }
    }
}
