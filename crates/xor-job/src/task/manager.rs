//! 与业务执行器独立的任务记录管理器。

use super::{BackgroundTask, TaskId, TaskProgress};
use std::collections::HashMap;

/// 管理被动状态记录；不会启动线程，也不会替代协作取消令牌。
pub struct BackgroundTaskManager {
    tasks: HashMap<TaskId, BackgroundTask>,
    next_task_id: u64,
}

impl BackgroundTaskManager {
    pub fn new() -> Self {
        Self {
            tasks: HashMap::new(),
            next_task_id: 1,
        }
    }

    pub fn submit_task(&mut self, name: String) -> TaskId {
        let task_id = TaskId::new(self.next_task_id);
        self.next_task_id += 1;
        self.tasks
            .insert(task_id, BackgroundTask::new(task_id, name));
        task_id
    }

    pub fn get_task(&self, task_id: TaskId) -> Option<&BackgroundTask> {
        self.tasks.get(&task_id)
    }
    pub fn get_task_mut(&mut self, task_id: TaskId) -> Option<&mut BackgroundTask> {
        self.tasks.get_mut(&task_id)
    }

    pub fn start_task(&mut self, task_id: TaskId) -> bool {
        if let Some(task) = self.tasks.get_mut(&task_id) {
            task.start();
            true
        } else {
            false
        }
    }

    pub fn update_task_progress(&mut self, task_id: TaskId, progress: TaskProgress) -> bool {
        if let Some(task) = self.tasks.get_mut(&task_id) {
            task.update_progress(progress);
            true
        } else {
            false
        }
    }

    pub fn complete_task(&mut self, task_id: TaskId) -> bool {
        if let Some(task) = self.tasks.get_mut(&task_id) {
            task.complete();
            true
        } else {
            false
        }
    }

    pub fn fail_task(&mut self, task_id: TaskId, error: String) -> bool {
        if let Some(task) = self.tasks.get_mut(&task_id) {
            task.fail(error);
            true
        } else {
            false
        }
    }

    pub fn cancel_task(&mut self, task_id: TaskId) -> bool {
        if let Some(task) = self
            .tasks
            .get_mut(&task_id)
            .filter(|task| !task.is_finished())
        {
            task.cancel();
            return true;
        }
        false
    }

    pub fn remove_task(&mut self, task_id: TaskId) -> bool {
        self.tasks.remove(&task_id).is_some()
    }
    pub fn active_tasks(&self) -> Vec<&BackgroundTask> {
        self.tasks
            .values()
            .filter(|task| !task.is_finished())
            .collect()
    }
    pub fn finished_tasks(&self) -> Vec<&BackgroundTask> {
        self.tasks
            .values()
            .filter(|task| task.is_finished())
            .collect()
    }
    pub fn all_tasks(&self) -> Vec<&BackgroundTask> {
        self.tasks.values().collect()
    }
    pub fn clear_finished_tasks(&mut self) {
        self.tasks.retain(|_, task| !task.is_finished());
    }
}

impl Default for BackgroundTaskManager {
    fn default() -> Self {
        Self::new()
    }
}
